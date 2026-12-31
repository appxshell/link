//! What the tests of hosts and clients share.

#![allow(dead_code, reason = "each test file uses a part of it")]

use std::{
    net::{Ipv4Addr, UdpSocket},
    path::{Path, PathBuf},
    time::Duration,
};

use iroh_relay::server::{RelayConfig, Server, ServerConfig};
use iroh_tickets::{Ticket as _, endpoint::EndpointTicket};
use link_core::{
    Client, ClientConfig, DeviceConnection, Host, HostConfig, Invitation, KeyStore, Management,
    PairingLink, Presence, StreamError,
    iroh::{
        Endpoint, EndpointAddr, EndpointId, RelayMode, RelayUrl, TransportAddr,
        endpoint::{Connection, ReadToEndError, presets},
    },
};
use tempfile::TempDir;
use tokio::time::{sleep, timeout};
use tokio_util::task::AbortOnDropHandle;

const PAIR: &[u8] = b"xshell/link/pair/1";
const CONTROL: &[u8] = b"xshell/link/ctl/1";

/// The app protocol of these tests.
pub const APP: &[u8] = b"xshell/test/1";

/// Long enough for any test.
pub const MINUTES: Duration = Duration::from_secs(5 * 60);

/// A state folder that doesn't exist yet, in a folder that goes away with the test.
pub fn state_folder() -> (TempDir, PathBuf) {
    let parent = tempfile::tempdir().unwrap();
    let folder = parent.path().join("link");
    (parent, folder)
}

pub fn host_config(folder: &Path) -> HostConfig {
    HostConfig {
        state_folder: folder.to_owned(),
        key_store: KeyStore::File,
        name: "Home computer".to_owned(),
        relays: RelayMode::Disabled,
        next_relays: Vec::new(),
        announce_locally: false,
        discovery: None,
        management: Management::Everyone,
        pairing_page: Some("https://app.example/pair".to_owned()),
        alpns: vec![APP.to_vec()],
    }
}

pub fn client_config(folder: &Path, name: &str) -> ClientConfig {
    ClientConfig {
        state_folder: folder.to_owned(),
        key_store: KeyStore::File,
        name: name.to_owned(),
        relays: RelayMode::Disabled,
        discovery: None,
    }
}

/// A new host with no relay, and the folder it goes away with.
pub async fn host() -> (Host, TempDir) {
    let (parent, folder) = state_folder();
    (Host::start(host_config(&folder)).await.unwrap(), parent)
}

/// A new client with no relay, and the folder it goes away with.
pub async fn client(name: &str) -> (Client, TempDir) {
    let (parent, folder) = state_folder();
    let client = Client::start(client_config(&folder, name)).await.unwrap();
    (client, parent)
}

pub fn read(invitation: &Invitation) -> PairingLink {
    invitation.link().parse().unwrap()
}

/// A host and a client that has just paired with it.
pub async fn paired() -> (Host, Client, [TempDir; 2]) {
    let (host, host_folder) = host().await;
    let (client, client_folder) = client("Aning's phone").await;
    let invitation = host.invite(MINUTES).await;
    client.pair(&read(&invitation)).await.unwrap();
    (host, client, [host_folder, client_folder])
}

/// Waits until the client reaches the host.
pub async fn comes_online(client: &Client, host: EndpointId) {
    let mut changes = client.changes();
    let online = async {
        while !matches!(client.presence(host), Some(Presence::Online { .. })) {
            changes.next().await;
        }
    };
    if timeout(Duration::from_secs(30), online).await.is_err() {
        panic!("it stays {:?}", client.presence(host));
    }
}

/// Sends `message` as one request and returns the answer.
pub async fn request(connection: &Connection, message: &str) -> String {
    let (mut send, mut receive) = connection.open_bi().await.unwrap();
    send.write_all(message.as_bytes()).await.unwrap();
    send.finish().unwrap();
    String::from_utf8(receive.read_to_end(1024).await.unwrap()).unwrap()
}

/// Sends `message` on a stream that the client opens, and returns the whole answer.
pub async fn ask(
    client: &Client,
    host: EndpointId,
    alpn: &[u8],
    message: &[u8],
) -> Result<Vec<u8>, StreamError> {
    let (mut send, mut receive) = client.open(host, alpn).await?;
    send.write_all(message).await?;
    send.finish().unwrap();
    match receive.read_to_end(1024).await {
        Ok(answer) => Ok(answer),
        Err(ReadToEndError::Read(error)) => Err(error.into()),
        Err(error) => panic!("{error}"),
    }
}

/// Accepts one device and answers its first request with its name. Dropping what this returns closes the connection, so
/// keep it until the answer has arrived.
pub async fn answer_next(host: &Host) -> DeviceConnection {
    let arrival = host.accept().await.unwrap();
    let (mut send, mut receive) = arrival.connection.accept_bi().await.unwrap();
    let message = String::from_utf8(receive.read_to_end(1024).await.unwrap()).unwrap();
    let answer = format!("{message}, {}", arrival.device.name);
    send.write_all(answer.as_bytes()).await.unwrap();
    send.finish().unwrap();
    arrival
}

/// A relay in this process.
pub async fn relay() -> (Server, RelayUrl) {
    let mut config = ServerConfig::default();
    config.relay = Some(RelayConfig::new((Ipv4Addr::LOCALHOST, 0)));
    let server = Server::spawn(config).await.unwrap();
    let url = format!("http://{}", server.http_addr().unwrap());
    (server, url.parse().unwrap())
}

/// The secret in a pairing link, and where it says the host is.
fn ticket(link: &str) -> ([u8; 16], EndpointAddr) {
    let (_, ticket) = link.split_once('#').unwrap();
    let digits = ticket.strip_prefix("link1").unwrap().to_ascii_uppercase();
    let bytes = data_encoding::BASE32_NOPAD
        .decode(digits.as_bytes())
        .unwrap();
    let (secret, host) = bytes.split_first_chunk().unwrap();
    let host = EndpointTicket::decode_bytes(host).unwrap();
    (*secret, host.endpoint_addr().clone())
}

/// A pairing link that says `host` is there.
fn link_to(secret: [u8; 16], host: EndpointAddr) -> PairingLink {
    let bytes = [&secret[..], &EndpointTicket::new(host).encode_bytes()].concat();
    let ticket = data_encoding::BASE32_NOPAD.encode(&bytes);
    let ticket = ticket.to_ascii_lowercase();
    format!("link1{ticket}").parse().unwrap()
}

/// The port that an invitation of the host leads to.
pub async fn port_of(host: &Host) -> u16 {
    let invitation = host.invite(MINUTES).await;
    let (_, address) = ticket(invitation.link());
    let mut on_this_computer = address.ip_addrs().filter(|address| address.is_ipv4());
    on_this_computer.next().unwrap().port()
}

/// Stops the host and holds its port. While what this returns is kept, the next start has to take another.
pub async fn stop_and_take_its_port(host: Host) -> UdpSocket {
    let port = port_of(&host).await;
    host.stop().await;
    drop(host);
    let taken = async {
        loop {
            if let Ok(socket) = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, port)) {
                break socket;
            }
            // The last tasks of its endpoint are still ending.
            sleep(Duration::from_millis(10)).await;
        }
    };
    timeout(Duration::from_secs(10), taken).await.unwrap()
}

/// A new host on `relays` that is on the same port at each start, with its configuration and the folder it goes away
/// with. Not every host is: other programs may have both ports that it picks.
pub async fn host_that_keeps_its_port(relays: RelayMode) -> (Host, HostConfig, TempDir) {
    for _ in 0..20 {
        let (parent, folder) = state_folder();
        let mut config = host_config(&folder);
        config.relays = relays.clone();
        let host = Host::start(config.clone()).await.unwrap();
        let port = port_of(&host).await;
        drop(stop_and_take_its_port(host).await);
        let host = Host::start(config.clone()).await.unwrap();
        if port_of(&host).await == port {
            return (host, config, parent);
        }
    }
    panic!("no host is on the same port when it starts again");
}

/// Stops the host and holds both ports that it picks. While what this returns is kept, the next start is on one that no
/// device can tell.
pub async fn stop_and_take_its_ports(host: Host, config: &HostConfig) -> [UdpSocket; 2] {
    let first = stop_and_take_its_port(host).await;
    let host = Host::start(config.clone()).await.unwrap();
    [first, stop_and_take_its_port(host).await]
}

/// `link` with only the relay in it, so that a device has no other way to begin with.
pub fn by_relay_only(link: &str) -> PairingLink {
    let (secret, mut host) = ticket(link);
    host.addrs.retain(TransportAddr::is_relay);
    assert!(!host.addrs.is_empty(), "the link holds a relay");
    link_to(secret, host)
}

/// A client that knows of no relay but those of its hosts.
pub async fn phone_without_relay() -> (Client, TempDir) {
    let (parent, folder) = state_folder();
    let mut config = client_config(&folder, "Phone");
    config.relays = RelayMode::custom([]);
    (Client::start(config).await.unwrap(), parent)
}

/// A host that a test plays by the protocols in `docs/reference/`, to be what a real one isn't at will: reachable
/// over its relay alone, and gone from link's own connection while it still answers the app's.
pub struct HandMadeHost {
    endpoint: Endpoint,
    _answering: AbortOnDropHandle<()>,
}

impl HandMadeHost {
    /// Ends each control connection after `stay`, and answers one request on each of the app's connections. Then it says
    /// nothing more there, and leaves the connection open.
    pub async fn start(relay: RelayUrl, stay: Duration) -> Self {
        let endpoint = Endpoint::builder(presets::Minimal)
            .relay_mode(RelayMode::custom([relay]))
            .clear_ip_transports()
            .alpns(vec![PAIR.to_vec(), CONTROL.to_vec(), APP.to_vec()])
            .bind()
            .await
            .unwrap();
        endpoint.online().await;
        let accepting = endpoint.clone();
        let answering = tokio::spawn(async move {
            while let Some(incoming) = accepting.accept().await {
                let connection = incoming.await.unwrap();
                tokio::spawn(async move {
                    if connection.alpn() == CONTROL {
                        let mut send = connection.open_uni().await.unwrap();
                        send.write_all(b"{}\n").await.unwrap();
                        let _ = timeout(stay, connection.closed()).await;
                        return;
                    }
                    let (mut send, mut receive) = connection.accept_bi().await.unwrap();
                    if connection.alpn() == PAIR {
                        receive.read_to_end(1024).await.unwrap();
                        send.write_all(br#"{"paired":{"host":"Hand-made"}}"#)
                            .await
                            .unwrap();
                        send.finish().unwrap();
                    } else {
                        receive.read_to_end(1024).await.unwrap();
                        send.write_all(b"once").await.unwrap();
                        send.finish().unwrap();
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

    pub fn id(&self) -> EndpointId {
        self.endpoint.id()
    }

    pub fn link(&self) -> PairingLink {
        link_to([7; 16], self.endpoint.addr())
    }
}
