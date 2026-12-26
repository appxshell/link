//! Whether a joined host can be reached, as its devices see it, and by which path.

mod support;

use std::time::{Duration, Instant};

use iroh_tickets::{Ticket as _, endpoint::EndpointTicket};
use link_core::{
    Client, Host, PairingLink, Path, Presence,
    iroh::{Endpoint, EndpointId, RelayMode, RelayUrl, endpoint::presets},
};
use support::{
    APP, MINUTES, by_relay_only, client, client_config, host_config, paired, read, relay,
    state_folder,
};
use tempfile::TempDir;
use tokio::{
    io::{AsyncBufReadExt, BufReader},
    time::timeout,
};
use tokio_util::task::AbortOnDropHandle;

const PAIR: &[u8] = b"xshell/link/pair/1";
const CONTROL: &[u8] = b"xshell/link/ctl/1";

/// Waits until the client sees the host as `wanted`, and returns how long that took.
async fn sees(client: &Client, host: EndpointId, wanted: impl Fn(Presence) -> bool) -> Duration {
    let start = Instant::now();
    let mut changes = client.changes();
    let seen = async {
        while !wanted(client.presence(host).unwrap()) {
            assert!(changes.next().await);
        }
    };
    if timeout(Duration::from_secs(30), seen).await.is_err() {
        panic!("it stays {:?}", client.presence(host));
    }
    start.elapsed()
}

/// A client that knows of no relay but those of its hosts.
async fn phone_without_relay() -> (Client, TempDir) {
    let (parent, folder) = state_folder();
    let mut config = client_config(&folder, "Phone");
    config.relays = RelayMode::custom([]);
    (Client::start(config).await.unwrap(), parent)
}

/// A host that this test plays by the protocols in `docs/reference/`, to be what a real one isn't at will: reachable
/// over its relay alone, and silent.
struct HandMadeHost {
    endpoint: Endpoint,
    _answering: AbortOnDropHandle<()>,
}

impl HandMadeHost {
    /// Answers `pings` pings on each connection, and then says nothing more.
    async fn start(relay: RelayUrl, pings: usize) -> Self {
        let endpoint = Endpoint::builder(presets::Minimal)
            .relay_mode(RelayMode::custom([relay]))
            .clear_ip_transports()
            .alpns(vec![PAIR.to_vec(), CONTROL.to_vec()])
            .bind()
            .await
            .unwrap();
        endpoint.online().await;
        let accepting = endpoint.clone();
        let answering = tokio::spawn(async move {
            while let Some(incoming) = accepting.accept().await {
                let connection = incoming.await.unwrap();
                tokio::spawn(async move {
                    let (mut send, mut receive) = connection.accept_bi().await.unwrap();
                    if connection.alpn() == PAIR {
                        receive.read_to_end(1024).await.unwrap();
                        send.write_all(br#"{"paired":{"host":"Hand-made"}}"#)
                            .await
                            .unwrap();
                        send.finish().unwrap();
                    } else {
                        let mut lines = BufReader::new(receive).lines();
                        for _ in 0..pings {
                            let Ok(Some(line)) = lines.next_line().await else {
                                return;
                            };
                            let pong = line.replace("ping", "pong") + "\n";
                            send.write_all(pong.as_bytes()).await.unwrap();
                        }
                        // With the stream still open: only the silence tells.
                        connection.closed().await;
                    }
                    connection.closed().await;
                });
            }
        });
        Self {
            endpoint,
            _answering: AbortOnDropHandle::new(answering),
        }
    }

    fn id(&self) -> EndpointId {
        self.endpoint.id()
    }

    fn link(&self) -> PairingLink {
        let host = EndpointTicket::new(self.endpoint.addr()).encode_bytes();
        let bytes = [&[7; 16][..], &host].concat();
        let ticket = data_encoding::BASE32_NOPAD.encode(&bytes);
        format!("link1{}", ticket.to_ascii_lowercase())
            .parse()
            .unwrap()
    }
}

fn online(presence: Presence) -> bool {
    matches!(presence, Presence::Online { .. })
}

#[tokio::test]
async fn a_host_is_online_until_it_stops() {
    let (host, phone, _folders) = paired().await;

    sees(&phone, host.id(), online).await;
    let app = timeout(Duration::from_millis(300), host.accept()).await;
    assert!(app.is_err(), "link's own connection stays with link");
    assert!(host.devices()[0].last_online.is_some());

    let (_, took) = tokio::join!(
        host.stop(),
        sees(&phone, host.id(), |now| now == Presence::Offline)
    );
    assert!(took < Duration::from_secs(1), "{took:?}");
}

#[tokio::test]
async fn a_direct_path_shows_as_direct() {
    let (host, phone, _folders) = paired().await;

    sees(&phone, host.id(), online).await;

    let Some(Presence::Online { path, round_trip }) = phone.presence(host.id()) else {
        panic!("it has just been online");
    };
    assert_eq!(path, Path::Direct);
    assert!(round_trip >= Duration::from_millis(1));
}

#[tokio::test]
async fn a_path_that_becomes_direct_shows_so() {
    let (_relay, url) = relay().await;
    let (_host_parent, host_folder) = state_folder();
    let mut config = host_config(&host_folder);
    config.relays = RelayMode::custom([url]);
    let host = Host::start(config).await.unwrap();
    let (phone, _phone_parent) = phone_without_relay().await;

    let invitation = host.invite(MINUTES).await;
    // The link leads over the relay alone, but both are on this computer.
    phone.pair(&by_relay_only(invitation.link())).await.unwrap();

    sees(
        &phone,
        host.id(),
        |now| matches!(now, Presence::Online { path, .. } if path == Path::Direct),
    )
    .await;
}

#[tokio::test]
async fn a_host_reached_by_its_relay_alone_shows_as_relayed() {
    let (_relay, url) = relay().await;
    let (phone, _phone_parent) = phone_without_relay().await;
    let host = HandMadeHost::start(url, usize::MAX).await;

    phone.pair(&host.link()).await.unwrap();

    sees(
        &phone,
        host.id(),
        |now| matches!(now, Presence::Online { path, .. } if path == Path::Relayed),
    )
    .await;
}

#[tokio::test]
async fn a_host_that_falls_silent_is_offline_though_its_connection_stands() {
    let (_relay, url) = relay().await;
    let (phone, _phone_parent) = phone_without_relay().await;
    let host = HandMadeHost::start(url, 1).await;
    phone.pair(&host.link()).await.unwrap();
    sees(&phone, host.id(), online).await;

    let took = sees(&phone, host.id(), |now| now == Presence::Offline).await;

    // iroh alone gives a relayed path 30 seconds.
    assert!(took < Duration::from_secs(15), "{took:?}");
}

#[tokio::test]
async fn a_host_that_vanishes_is_offline_within_15_seconds() {
    let (host, phone, _folders) = paired().await;
    sees(&phone, host.id(), online).await;
    let id = host.id();

    // No goodbye.
    drop(host);

    let took = sees(&phone, id, |now| now == Presence::Offline).await;
    assert!(took < Duration::from_secs(15), "{took:?}");
}

#[tokio::test]
async fn a_host_that_comes_back_is_online_again() {
    let (_relay, url) = relay().await;
    let (_host_parent, host_folder) = state_folder();
    let mut config = host_config(&host_folder);
    config.relays = RelayMode::custom([url]);
    let host = Host::start(config.clone()).await.unwrap();
    let (phone, _phone_parent) = phone_without_relay().await;
    let invitation = host.invite(MINUTES).await;
    phone.pair(&read(&invitation)).await.unwrap();
    sees(&phone, host.id(), online).await;

    tokio::join!(
        host.stop(),
        sees(&phone, host.id(), |now| now == Presence::Offline)
    );
    drop(host);
    let host = Host::start(config).await.unwrap();

    sees(&phone, host.id(), online).await;
}

#[tokio::test]
async fn a_revoked_device_is_told_and_is_online_again_once_it_has_paired_again() {
    let (host, phone, _folders) = paired().await;
    sees(&phone, host.id(), online).await;

    host.revoke(phone.id()).await.unwrap();
    sees(&phone, host.id(), |now| now == Presence::NotPaired).await;

    let invitation = host.invite(MINUTES).await;
    phone.pair(&read(&invitation)).await.unwrap();
    sees(&phone, host.id(), online).await;
}

#[tokio::test]
async fn only_joined_hosts_have_a_presence() {
    let (host, phone, folders) = paired().await;
    sees(&phone, host.id(), online).await;
    let (stranger, _folder) = client("Stranger").await;
    assert_eq!(stranger.presence(host.id()), None);

    phone.forget(host.id()).await.unwrap();
    assert_eq!(phone.presence(host.id()), None);

    let mut changes = phone.changes();
    phone.stop().await;
    drop(phone);
    // One change may have been waiting.
    while timeout(Duration::from_secs(5), changes.next())
        .await
        .unwrap()
    {}
    drop(folders);
}

#[tokio::test]
async fn a_client_that_starts_again_looks_for_its_hosts() {
    let (host, phone, folders) = paired().await;
    phone.stop().await;
    assert_eq!(phone.presence(host.id()), Some(Presence::Offline));
    drop(phone);

    let config = client_config(&folders[1].path().join("link"), "Phone");
    let phone = Client::start(config).await.unwrap();

    assert_eq!(phone.presence(host.id()), Some(Presence::Connecting));
    sees(&phone, host.id(), online).await;
    // The app's own connections are still its own.
    let _connection = phone.connect(host.id(), APP).await.unwrap();
    assert_eq!(host.accept().await.unwrap().device.id, phone.id());
}
