//! The iroh endpoint, which only this module makes, the codes link closes connections with, the path a connection takes,
//! the lines that link's own protocols say on one, and why a stream breaks off.

mod lines;
mod stream;

use std::{
    net::{Ipv4Addr, Ipv6Addr},
    time::Duration,
};

use iroh::{
    Endpoint, RelayMode, SecretKey,
    endpoint::{BindError, BindOpts, Builder, Connection, ConnectionError, VarInt, presets},
};

use serde::{Deserialize, Serialize};
use tokio::{select, time::sleep};

pub(crate) use self::lines::{Lines, say};
pub use self::stream::StreamError;

use crate::discovery::{LocalSearch, ports_of};

/// What a host closes a connection with when the device isn't on its roster, or has just been taken off it.
///
/// Codes from `0x6c696e00` to `0x6c696eff` are link's. An app closes its connections with others.
pub const NOT_PAIRED: VarInt = VarInt::from_u32(0x6c69_6e01);

/// What a host closes the connection of a device with that was still deciding whether to join when the invitation ended.
pub(crate) const INVITATION_OVER: VarInt = VarInt::from_u32(0x6c69_6e02);

/// Closes a connection that has done its work.
pub(crate) const DONE: VarInt = VarInt::from_u32(0);

/// The start of every ALPN that is link's own.
pub(crate) const RESERVED_ALPNS: &[u8] = b"xshell/link/";

/// Opens the endpoint of a client. It uses the relays given and looks for hosts on the local network, beside the
/// addresses it is given. Nobody can connect to it.
pub(crate) async fn open_client_endpoint(
    key: SecretKey,
    relays: RelayMode,
) -> Result<Endpoint, BindError> {
    builder(key, relays, Vec::new())
        .address_lookup(LocalSearch)
        .bind()
        .await
}

/// Opens the endpoint of a host, which can be reached only by who has its address, on one of [its ports](ports_of) unless
/// neither can be had. A device on the same network then finds the host again, with no relay in between.
pub(crate) async fn open_host_endpoint(
    key: SecretKey,
    relays: RelayMode,
    alpns: Vec<Vec<u8>>,
) -> Result<Endpoint, BindError> {
    for port in ports_of(key.public()) {
        let on_port = builder(key.clone(), relays.clone(), alpns.clone())
            .bind_addr((Ipv4Addr::UNSPECIFIED, port))
            .and_then(|builder| {
                // As iroh does without a port: not every computer has IPv6.
                let optional = BindOpts::default().set_is_required(false);
                builder.bind_addr_with_opts((Ipv6Addr::UNSPECIFIED, port), optional)
            });
        if let Ok(builder) = on_port {
            match builder.bind().await {
                Ok(endpoint) => return Ok(endpoint),
                Err(error) => tracing::debug!(%error, port, "one of the host's ports isn't free"),
            }
        }
    }
    builder(key, relays, alpns).bind().await
}

/// Opens an endpoint for one short code, under an identity made for it. It is on the relays given and nowhere else, so
/// that a stranger who connects isn't told any address of this computer.
pub(crate) async fn open_code_endpoint(
    relays: RelayMode,
    alpns: Vec<Vec<u8>>,
) -> Result<Endpoint, BindError> {
    builder(SecretKey::generate(), relays, alpns)
        .clear_ip_transports()
        .bind()
        .await
}

fn builder(key: SecretKey, relays: RelayMode, alpns: Vec<Vec<u8>>) -> Builder {
    Endpoint::builder(presets::Minimal)
        .secret_key(key)
        .relay_mode(relays)
        .alpns(alpns)
}

/// The way a connection's data travels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Path {
    /// From one device to the other.
    Direct,
    /// Through a relay, which sees which devices talk and when, but not what they say.
    Relayed,
}

/// How often [`watch_path`] looks at the round trip, which changes without telling.
const LOOK: Duration = Duration::from_secs(4);

/// Calls `show` with the path a connection uses and its round trip, now, whenever it takes another and every few seconds.
/// Never ends; drop it with the connection.
pub(crate) async fn watch_path(connection: &Connection, show: impl Fn(Path, Duration)) {
    let mut paths = connection.paths_stream();
    let mut last = None;
    loop {
        // Between two paths there is none for a moment.
        if let Some((path, round_trip)) = path_now(connection) {
            // People read it in milliseconds; less would only be news for nobody.
            show(
                path,
                Duration::from_millis(round_trip.as_millis().max(1) as u64),
            );
        }
        select! {
            taken = paths.wait_any(|path| path.is_selected() && Some(path.id()) != last) => match taken {
                Some(path) => last = Some(path.id()),
                // The connection has ended.
                None => std::future::pending().await,
            },
            () = sleep(LOOK) => {}
        }
    }
}

/// The path a connection uses now and its round trip; `None` while it is between two.
fn path_now(connection: &Connection) -> Option<(Path, Duration)> {
    let paths = connection.paths();
    // iroh selects one path for all connections with a device. While one of them is left over from before the device
    // vanished, that is the old one, which a newer connection doesn't have: that one uses the best of its own.
    let path = paths.iter().find(|path| path.is_selected()).or_else(|| {
        paths
            .iter()
            .min_by_key(|path| (path.is_relay(), path.rtt()))
    })?;
    let way = if path.is_relay() {
        Path::Relayed
    } else {
        Path::Direct
    };
    Some((way, path.rtt()))
}

/// Whether a connection ended because the host doesn't trust this device.
pub(crate) fn means_not_paired(error: &ConnectionError) -> bool {
    matches!(error, ConnectionError::ApplicationClosed(closed) if closed.error_code == NOT_PAIRED)
}
