//! What the tests of hosts and clients share.

#![allow(dead_code, reason = "each test file uses a part of it")]

use std::{
    net::Ipv4Addr,
    path::{Path, PathBuf},
    time::Duration,
};

use iroh_relay::server::{RelayConfig, Server, ServerConfig};
use iroh_tickets::{Ticket as _, endpoint::EndpointTicket};
use link_core::{
    Client, ClientConfig, DeviceConnection, Host, HostConfig, Invitation, KeyStore, PairingLink,
    iroh::{RelayMode, RelayUrl, TransportAddr, endpoint::Connection},
};
use tempfile::TempDir;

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

/// Sends `message` as one request and returns the answer.
pub async fn request(connection: &Connection, message: &str) -> String {
    let (mut send, mut receive) = connection.open_bi().await.unwrap();
    send.write_all(message.as_bytes()).await.unwrap();
    send.finish().unwrap();
    String::from_utf8(receive.read_to_end(1024).await.unwrap()).unwrap()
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

/// `link` with only the relay in it, so that a device has no other way to begin with.
pub fn by_relay_only(link: &str) -> PairingLink {
    let (page, ticket) = link.split_once('#').unwrap();
    let digits = ticket.strip_prefix("link1").unwrap().to_ascii_uppercase();
    let bytes = data_encoding::BASE32_NOPAD
        .decode(digits.as_bytes())
        .unwrap();
    let (secret, host) = bytes.split_at(16);
    let mut host = EndpointTicket::decode_bytes(host)
        .unwrap()
        .endpoint_addr()
        .clone();
    host.addrs.retain(TransportAddr::is_relay);
    assert!(!host.addrs.is_empty(), "the link holds a relay");
    let bytes = [secret, &EndpointTicket::new(host).encode_bytes()].concat();
    let ticket = data_encoding::BASE32_NOPAD.encode(&bytes);
    format!("{page}#link1{}", ticket.to_ascii_lowercase())
        .parse()
        .unwrap()
}
