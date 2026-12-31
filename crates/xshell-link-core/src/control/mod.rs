//! The control protocol, `xshell/link/ctl/1`: a connection that a device keeps to its host for as long as both are there.
//! While it stands each sees the other online, and QUIC itself tells when one of them is gone. On it the host says where
//! it is found.
//!
//! The messages are in `docs/reference/control.md`. One line of JSON each, on one stream that the host opens.

use std::{error::Error, net::SocketAddr, time::Duration};

use iroh::{
    Endpoint, EndpointAddr, RelayUrl, TransportAddr, Watcher,
    endpoint::{ConnectOptions, Connection, QuicTransportConfig, VarInt},
};
use serde::{Deserialize, Serialize};
use tokio::{select, time::timeout};

use crate::connection::{DONE, Lines, Path, means_not_paired, say, watch_path};

pub(crate) const ALPN: &[u8] = b"xshell/link/ctl/1";

/// How long one side may be silent before the other takes it to be gone: long enough for two lost keep-alives. The
/// device asks for it when it connects, and QUIC then holds both to it.
///
/// QUIC counts anew when a side first says something after it last heard the other, so it can take a keep-alive longer: 3
/// seconds at the device, and at the host iroh's own 5. Both stay within the 15 that `docs/design/connections.md` promises.
const SILENCE: Duration = Duration::from_secs(9);

/// How often a device says that it is there, when nothing else is said. The host's answer says the same of the host.
const KEEP_ALIVE: Duration = Duration::from_secs(3);

/// How long a device tries to reach its host, and waits for the first word. One that needs longer is as good as offline.
const REACH: Duration = Duration::from_secs(12);

type BoxError = Box<dyn Error + Send + Sync>;

/// Whether a device on the roster is there now, as its host sees it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DevicePresence {
    /// Its program is running and connected.
    Online {
        /// The way data travels to it now.
        path: Path,
        /// How long a message there and back takes on that path.
        round_trip: Duration,
    },
    /// It isn't. A phone's app is offline soon after it leaves the screen.
    Offline,
}

/// One line. Fields that this version doesn't know are ignored, so that later ones can say more.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Line {
    /// Where devices find the host.
    #[serde(skip_serializing_if = "Option::is_none")]
    address: Option<HostAddress>,
}

/// Where a host is found: what its devices remember for the next time.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct HostAddress {
    /// Every relay it may be at, now or later.
    relays: Vec<RelayUrl>,
    /// Its own addresses, on its network and as others see it.
    direct: Vec<SocketAddr>,
}

impl HostAddress {
    /// The most that a host says of each, so that it fits in a line.
    const MOST_RELAYS: usize = 8;
    const MOST_DIRECT: usize = 24;

    fn new(relays: &[RelayUrl], now: &EndpointAddr) -> Self {
        Self {
            relays: relays.iter().take(Self::MOST_RELAYS).cloned().collect(),
            direct: now.ip_addrs().take(Self::MOST_DIRECT).copied().collect(),
        }
    }

    /// What a device remembers that knew `before`. Where the host names no relay, or no address of its own, those known
    /// before stay: it may be without only for now, and an old one does no harm.
    pub(crate) fn after(self, before: &EndpointAddr) -> EndpointAddr {
        let mut after = EndpointAddr::new(before.id)
            .with_addrs(self.relays.into_iter().map(TransportAddr::Relay))
            .with_addrs(self.direct.into_iter().map(TransportAddr::Ip));
        if after.relay_urls().next().is_none() {
            after
                .addrs
                .extend(before.relay_urls().cloned().map(TransportAddr::Relay));
        }
        if after.ip_addrs().next().is_none() {
            after
                .addrs
                .extend(before.ip_addrs().copied().map(TransportAddr::Ip));
        }
        after
    }
}

/// How a device's time with its host ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Ended {
    /// The host doesn't trust this device any more.
    NotPaired,
    /// The host left, or has been silent for too long.
    Gone,
}

/// The host's side: tells a device where `endpoint` is found, now and on every change, and calls `online` with the path
/// and its round trip, until the device leaves. `relays` are all that devices should know, and not only the one the host is
/// at.
pub(crate) async fn keep(
    connection: &Connection,
    endpoint: &Endpoint,
    relays: &[RelayUrl],
    online: impl Fn(Path, Duration),
) -> Result<(), BoxError> {
    let tell = async {
        let mut send = connection.open_uni().await?;
        let mut watcher = endpoint.watch_addr();
        let mut now = watcher.get();
        loop {
            let address = Some(HostAddress::new(relays, &now));
            say(&mut send, &Line { address }).await?;
            now = watcher.updated().await?;
        }
    };
    select! {
        ended = tell => ended,
        () = watch_path(connection, online) => Ok(()),
        _ = connection.closed() => Ok(()),
    }
}

/// Connects a device to its host for [`stay`]; `None` when the host can't be reached.
pub(crate) async fn connect(endpoint: &Endpoint, host: EndpointAddr) -> Option<Connection> {
    // iroh's own patience on a relayed path is 30 seconds, to outlast the relay's reconnecting. Nothing is lost when this
    // connection ends: the device makes another.
    let transport = QuicTransportConfig::builder()
        .max_idle_timeout(Some(VarInt::from_u32(SILENCE.as_millis() as u32).into()))
        .keep_alive_interval(KEEP_ALIVE)
        .default_path_keep_alive_interval(KEEP_ALIVE)
        .build();
    let options = ConnectOptions::new().with_transport_config(transport);
    let connect = async {
        let connecting = endpoint.connect_with_opts(host, ALPN, options).await?;
        Ok::<_, BoxError>(connecting.await?)
    };
    timeout(REACH, connect).await.ok()?.ok()
}

/// The device's side: stays with the host until one of them leaves, and calls `online` with the path and its round trip,
/// and `found_at` with each address the host tells. Closes the connection.
pub(crate) async fn stay<Saving: Future<Output = ()>>(
    connection: &Connection,
    online: impl Fn(Path, Duration),
    found_at: impl Fn(HostAddress) -> Saving,
) -> Ended {
    let talk = async {
        // Connected is not yet online: the host may be about to turn this device away. One that lets it in says so by its
        // first line.
        let first = async {
            let mut lines = Lines::new(connection.accept_uni().await?);
            let first = lines.next::<Line>().await?;
            Ok::<_, BoxError>((lines, first))
        };
        let (mut lines, mut line) = timeout(REACH, first).await??;
        let listen = async {
            while let Some(Line { address }) = line {
                if let Some(address) = address {
                    found_at(address).await;
                }
                line = lines.next().await?;
            }
            Ok::<_, BoxError>(())
        };
        select! {
            ended = listen => ended,
            () = watch_path(connection, online) => Ok(()),
        }
    };
    if let Err(error) = talk.await {
        tracing::debug!(%error, "lost touch with the host");
    }
    let not_paired = connection
        .close_reason()
        .is_some_and(|reason| means_not_paired(&reason));
    connection.close(DONE, b"done");
    if not_paired {
        Ended::NotPaired
    } else {
        Ended::Gone
    }
}
