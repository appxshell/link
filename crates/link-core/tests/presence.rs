//! Whether a joined host can be reached, as its devices see it, and by which path.

mod support;

use std::time::{Duration, Instant};

use link_core::{
    Client, DevicePresence, Host, Path, Presence,
    http::Request,
    iroh::{EndpointId, RelayMode},
};
use support::{
    APP, HandMadeHost, MINUTES, by_relay_only, client, client_config, host_config, paired,
    phone_without_relay, read, relay, state_folder,
};
use tokio::time::timeout;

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

/// Waits until the host sees the device as `wanted`, and returns how long that took.
async fn has(host: &Host, device: EndpointId, wanted: impl Fn(DevicePresence) -> bool) -> Duration {
    let start = Instant::now();
    let mut changes = host.changes();
    let seen = async {
        while !wanted(host.presence(device).unwrap()) {
            assert!(changes.next().await);
        }
    };
    if timeout(Duration::from_secs(30), seen).await.is_err() {
        panic!("it stays {:?}", host.presence(device));
    }
    start.elapsed()
}

/// Makes a change and waits until the host tells of one.
async fn until(host: &Host, change: impl AsyncFnOnce()) {
    let mut changes = host.changes();
    change().await;
    let told = timeout(Duration::from_secs(5), changes.next()).await;
    assert!(told.expect("the host tells"));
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
    let host = HandMadeHost::start(url, MINUTES).await;

    phone.pair(&host.link()).await.unwrap();

    sees(
        &phone,
        host.id(),
        |now| matches!(now, Presence::Online { path, .. } if path == Path::Relayed),
    )
    .await;
}

#[tokio::test]
async fn a_host_whose_relay_is_gone_is_offline_within_15_seconds() {
    let (relay, url) = relay().await;
    let (phone, _phone_parent) = phone_without_relay().await;
    let host = HandMadeHost::start(url, MINUTES).await;
    phone.pair(&host.link()).await.unwrap();
    sees(&phone, host.id(), online).await;

    // Nobody says goodbye.
    relay.shutdown().await.unwrap();

    let took = sees(&phone, host.id(), |now| now == Presence::Offline).await;
    // iroh alone gives a relayed path 30 seconds.
    assert!(took < Duration::from_secs(15), "{took:?}");
}

#[tokio::test]
async fn a_device_that_vanishes_is_offline_within_15_seconds() {
    let (host, phone, _folders) = paired().await;
    let id = phone.id();
    has(&host, id, |now| now != DevicePresence::Offline).await;

    // No goodbye.
    drop(phone);

    let took = has(&host, id, |now| now == DevicePresence::Offline).await;
    assert!(took < Duration::from_secs(15), "{took:?}");
}

#[tokio::test]
async fn a_device_that_vanished_is_online_again_as_soon_as_it_is_back() {
    let (host, phone, folders) = paired().await;
    let id = phone.id();
    // A connection for requests outlasts the one that tells who is there.
    let request = Request::get("/").body(String::new()).unwrap();
    phone.fetch(host.id(), request).await.unwrap();
    has(&host, id, |now| now != DevicePresence::Offline).await;

    // No goodbye.
    drop(phone);
    has(&host, id, |now| now == DevicePresence::Offline).await;
    let folder = folders[1].path().join("link");
    let phone = Client::start(client_config(&folder, "Aning's phone"))
        .await
        .unwrap();
    assert_eq!(phone.id(), id);
    sees(&phone, host.id(), online).await;

    let took = has(&host, id, |now| now != DevicePresence::Offline).await;
    assert!(took < Duration::from_secs(5), "{took:?}");
}

#[tokio::test]
async fn a_host_sees_its_device_come_and_go() {
    let (host, phone, _folders) = paired().await;

    has(
        &host,
        phone.id(),
        |now| matches!(now, DevicePresence::Online { path, .. } if path == Path::Direct),
    )
    .await;

    let (_, took) = tokio::join!(
        phone.stop(),
        has(&host, phone.id(), |now| now == DevicePresence::Offline)
    );
    assert!(took < Duration::from_secs(1), "{took:?}");
}

#[tokio::test]
async fn a_host_tells_of_changes_to_its_roster() {
    let (host, phone, _folders) = paired().await;
    has(&host, phone.id(), |now| now != DevicePresence::Offline).await;
    let id = phone.id();

    until(&host, async || {
        host.rename(id, "Work phone").await.unwrap();
    })
    .await;
    assert_eq!(host.devices()[0].name, "Work phone");

    until(&host, async || {
        host.revoke(id).await.unwrap();
    })
    .await;
    assert_eq!(host.presence(id), None);

    let mut changes = host.changes();
    host.stop().await;
    drop(host);
    // What came before counts once.
    let over = async { while changes.next().await {} };
    timeout(Duration::from_secs(5), over).await.unwrap();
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
