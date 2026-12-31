//! A device that finds its host on the local network, with no relay and only an old address.

mod support;

use std::{fs, path::Path, time::Duration};

use support::{
    MINUTES, client_config, comes_online, host_config, phone_without_relay, read, state_folder,
};
#[cfg(not(target_vendor = "apple"))]
use support::{port_of, stop_and_take_its_ports};
use tempfile::TempDir;
use tokio::time::{sleep, timeout};
use xshell_link_core::{Client, Host, HostConfig, Presence, iroh::EndpointId};

/// A host, and a phone that has paired with it and since then knows only an address where nobody is.
async fn host_and_misled_phone(
    set: impl FnOnce(&mut HostConfig),
) -> (Host, HostConfig, Client, [TempDir; 2]) {
    let (host_parent, folder) = state_folder();
    let mut config = host_config(&folder);
    set(&mut config);
    let host = Host::start(config.clone()).await.unwrap();
    let (phone, phone_parent) = phone_without_relay().await;
    let code = read(&host.create_code(MINUTES).await);
    phone.pair(&code).await.unwrap();
    phone.stop().await;
    drop(phone);

    let folder = phone_parent.path().join("link");
    mislead(&folder);
    let phone = Client::start(client_config(&folder, "Phone"))
        .await
        .unwrap();
    (host, config, phone, [host_parent, phone_parent])
}

/// Replaces what the client in `folder` knows of where its host is.
fn mislead(folder: &Path) {
    let file = folder.join("hosts.json");
    let mut list: serde_json::Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    // From a range that is for examples only.
    list["hosts"][0]["addresses"] = serde_json::json!([{ "Ip": "192.0.2.1:9" }]);
    fs::write(file, list.to_string()).unwrap();
}

#[tokio::test]
async fn a_host_whose_address_has_changed_is_found() {
    let (host, _, phone, _folders) =
        host_and_misled_phone(|host| host.announce_locally = true).await;

    comes_online(&phone, host.id()).await;
}

/// macOS and phones ask the system, which doesn't tell the port.
#[cfg(not(target_vendor = "apple"))]
#[tokio::test]
async fn a_host_that_had_to_take_another_port_is_found() {
    let (host, config, phone, _folders) =
        host_and_misled_phone(|host| host.announce_locally = true).await;
    let before = port_of(&host).await;

    let _taken = stop_and_take_its_ports(host, &config).await;
    let host = Host::start(config).await.unwrap();

    assert_ne!(port_of(&host).await, before);
    comes_online(&phone, host.id()).await;
}

#[tokio::test]
async fn a_host_that_isnt_announced_isnt_found() {
    let (host, _, phone, _folders) =
        host_and_misled_phone(|host| host.announce_locally = false).await;

    // An announced one is found in less.
    sleep(Duration::from_secs(5)).await;

    assert!(!matches!(
        phone.presence(host.id()),
        Some(Presence::Online { .. })
    ));
}

/// The name is that of `docs/reference/local-network.md`.
#[tokio::test]
async fn a_phones_system_can_ask_for_the_host() {
    let (_parent, folder) = state_folder();
    let mut config = host_config(&folder);
    config.announce_locally = true;
    let host = Host::start(config).await.unwrap();

    let addresses = timeout(Duration::from_secs(10), addresses_of(&name_of(host.id())))
        .await
        .unwrap();

    assert!(addresses >= 1);
}

/// How many addresses `<name>.local` has. macOS asks as an iPhone does, so it is asked itself.
#[cfg(target_vendor = "apple")]
async fn addresses_of(name: &str) -> usize {
    let there = (format!("{name}.local"), 0);
    tokio::net::lookup_host(there).await.unwrap().count()
}

/// How many addresses `<name>.local` has, by the question that Android sends.
#[cfg(not(target_vendor = "apple"))]
async fn addresses_of(name: &str) -> usize {
    let mut question = vec![0x12, 0x34, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0];
    question.push(name.len() as u8);
    question.extend(name.as_bytes());
    // `local`, the end of the name, then an address of IPv4 on the Internet.
    question.extend(b"\x05local\0\0\x01\0\x01");
    let socket = tokio::net::UdpSocket::bind("0.0.0.0:0").await.unwrap();
    let mut answer = [0; 1500];
    loop {
        socket.send_to(&question, "224.0.0.251:5353").await.unwrap();
        if let Ok(read) = timeout(Duration::from_secs(1), socket.recv(&mut answer)).await {
            read.unwrap();
            break;
        }
    }
    assert_eq!(answer[..2], question[..2]);
    u16::from_be_bytes([answer[6], answer[7]]).into()
}

fn name_of(host: EndpointId) -> String {
    let digest = blake3::derive_key("link.xshell 2026-12-26 local network name", host.as_bytes());
    let name = data_encoding::BASE32_NOPAD.encode(&digest[..16]);
    name.to_ascii_lowercase()
}
