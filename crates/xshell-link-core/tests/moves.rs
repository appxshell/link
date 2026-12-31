//! A host that starts again elsewhere, and the paired devices that still find it.

mod support;

use std::{fs, path::Path, time::Duration};

use support::{
    MINUTES, by_relay_only, client, client_config, comes_online, host_config,
    host_that_keeps_its_port, paired, phone_without_relay, port_of, read, relay, state_folder,
    stop_and_take_its_port, stop_and_take_its_ports,
};
use tokio::time::{sleep, timeout};
use xshell_link_core::{
    Client, Host, HostConfig, KeyStore, Presence,
    iroh::{RelayMode, SecretKey},
};

/// Waits until the client in `folder` has saved an address of its host with `part` in it.
async fn remembers(folder: &Path, part: &str) {
    let saved = async {
        loop {
            let hosts = fs::read_to_string(folder.join("hosts.json")).unwrap();
            if hosts.contains(part) {
                break;
            }
            sleep(Duration::from_millis(20)).await;
        }
    };
    let saved = timeout(Duration::from_secs(10), saved).await;
    saved.unwrap_or_else(|_| panic!("{part} isn't remembered"));
}

#[tokio::test]
async fn a_host_with_no_relay_is_found_where_it_was() {
    let (host, config, _host_parent) = host_that_keeps_its_port(RelayMode::Disabled).await;
    let (phone, _phone_parent) = client("Phone").await;
    phone
        .pair(&read(&host.create_code(MINUTES).await))
        .await
        .unwrap();
    comes_online(&phone, host.id()).await;
    let port = port_of(&host).await;

    drop(stop_and_take_its_port(host).await);
    let host = Host::start(config).await.unwrap();

    assert_eq!(port_of(&host).await, port);
    comes_online(&phone, host.id()).await;
}

/// With no relay and unannounced, the device has only the address it knows.
#[tokio::test]
async fn a_host_that_cant_have_its_port_is_found_on_its_other_one() {
    // Where the system keeps the first port back, the host is on the other one from the beginning.
    let (host, phone, folders) = loop {
        let pair = paired().await;
        if port_of(&pair.0).await >= 49152 {
            break pair;
        }
    };
    let id = host.id();
    comes_online(&phone, id).await;
    let before = port_of(&host).await;

    let _taken = stop_and_take_its_port(host).await;
    let mut changes = phone.changes();
    while phone.presence(id) != Some(Presence::Offline) {
        changes.next().await;
    }
    let config = host_config(&folders[0].path().join("link"));
    let host = Host::start(config.clone()).await.unwrap();

    let after = port_of(&host).await;
    assert_ne!(after, before);
    comes_online(&phone, id).await;

    // It stays there as long as the first can't be had.
    drop(stop_and_take_its_port(host).await);
    let host = Host::start(config).await.unwrap();
    assert_eq!(port_of(&host).await, after);
}

#[tokio::test]
async fn a_host_whose_port_is_taken_starts_on_another() {
    let key = SecretKey::generate();
    let start = async |folder: &Path| {
        let config = HostConfig {
            key_store: KeyStore::Supplied(key.clone()),
            ..host_config(folder)
        };
        Host::start(config).await.unwrap()
    };
    let ((_first, first), (_second, second)) = (state_folder(), state_folder());

    let (first, second) = (start(&first).await, start(&second).await);

    assert_eq!(first.id(), second.id());
    assert_ne!(port_of(&first).await, port_of(&second).await);
}

#[tokio::test]
async fn a_host_moves_to_another_relay_and_nobody_pairs_again() {
    let ((_old, old), (_new, new)) = (relay().await, relay().await);
    let (_host_parent, folder) = state_folder();
    let mut config = host_config(&folder);
    config.relays = RelayMode::custom([old]);
    config.next_relays = vec![new.clone()];
    let host = Host::start(config.clone()).await.unwrap();
    let id = host.id();
    let (phone, phone_parent) = phone_without_relay().await;
    let phone_folder = phone_parent.path().join("link");
    let code = by_relay_only(host.create_code(MINUTES).await.text());
    phone.pair(&code).await.unwrap();
    remembers(&phone_folder, new.as_str()).await;

    // Away while the host moves, and only the relay is known.
    phone.stop().await;
    drop(phone);
    let _taken = stop_and_take_its_ports(host, &config).await;
    drop(_old);
    config.relays = RelayMode::custom([new]);
    config.next_relays = Vec::new();
    let host = Host::start(config).await.unwrap();
    host.create_code(MINUTES).await;

    let mut config = client_config(&phone_folder, "Phone");
    config.relays = RelayMode::custom([]);
    let phone = Client::start(config).await.unwrap();
    comes_online(&phone, id).await;
    // Where it is now, for the next time.
    let now = port_of(&host).await;
    remembers(&phone_folder, &format!(":{now}")).await;
}

#[tokio::test]
async fn a_host_without_its_relay_for_now_is_still_known_by_it() {
    let (_relay, url) = relay().await;
    let relays = RelayMode::custom([url.clone()]);
    let (host, mut config, _host_parent) = host_that_keeps_its_port(relays).await;
    let id = host.id();
    let (phone, phone_parent) = phone_without_relay().await;
    let phone_folder = phone_parent.path().join("link");
    phone
        .pair(&read(&host.create_code(MINUTES).await))
        .await
        .unwrap();
    comes_online(&phone, id).await;
    let port = port_of(&host).await;

    drop(stop_and_take_its_port(host).await);
    config.relays = RelayMode::Disabled;
    let host = Host::start(config).await.unwrap();
    // The phone has nothing else to find it by.
    assert_eq!(port_of(&host).await, port);
    let mut changes = phone.changes();
    while phone.presence(id) != Some(Presence::Offline) {
        changes.next().await;
    }
    comes_online(&phone, id).await;

    remembers(&phone_folder, url.as_str()).await;
    drop(host);
}
