//! A host managed from the devices that have paired with it.

mod support;

use std::{
    fs,
    sync::{Arc, Mutex},
    time::Duration,
};

use link_core::{
    ChangeError, Client, CodeError, DevicePresence, Host, ManageError, Management,
    ManagementRequest, Presence, StreamError,
    iroh::{EndpointId, endpoint::ConnectionError},
};
use serde_json::{Value, json};
use support::{
    APP, MINUTES, answer_next, client, client_config, comes_online, host_config, paired, read,
    request, state_folder,
};
use tempfile::TempDir;
use tokio::{
    io::{AsyncBufReadExt, BufReader},
    time::timeout,
};

const SOON: Duration = Duration::from_secs(5);

/// One more device that has paired with `host`.
async fn another(host: &Host, name: &str) -> (Client, TempDir) {
    let (device, folder) = client(name).await;
    let invitation = host.invite(MINUTES).await;
    device.pair(&read(&invitation)).await.unwrap();
    (device, folder)
}

/// A host with this policy, and two devices.
async fn managed_by(management: Management) -> (Host, [Client; 2], [TempDir; 3]) {
    let (parent, folder) = state_folder();
    let mut config = host_config(&folder);
    config.management = management;
    let host = Host::start(config).await.unwrap();
    let (phone, phone_folder) = another(&host, "Phone").await;
    let (laptop, laptop_folder) = another(&host, "Laptop").await;
    (host, [phone, laptop], [parent, phone_folder, laptop_folder])
}

fn names(host: &Host) -> Vec<String> {
    host.devices().into_iter().map(|it| it.name).collect()
}

fn not_allowed<T: std::fmt::Debug>(answer: Result<T, ManageError>) {
    assert!(matches!(answer, Err(ManageError::NotAllowed)), "{answer:?}");
}

#[tokio::test]
async fn a_device_sees_the_devices_of_its_host() {
    let (host, [phone, laptop], _folders) = managed_by(Management::Everyone).await;
    comes_online(&phone, host.id()).await;
    laptop.stop().await;
    timeout(SOON, async {
        let mut changes = host.changes();
        while host.presence(phone.id()) == Some(DevicePresence::Offline)
            || host.presence(laptop.id()) != Some(DevicePresence::Offline)
        {
            changes.next().await;
        }
    })
    .await
    .unwrap();

    let devices = phone.devices_of(host.id()).await.unwrap();

    let seen: Vec<_> = devices.iter().map(|it| it.device.clone()).collect();
    assert_eq!(seen, host.devices());
    assert!(matches!(devices[0].presence, DevicePresence::Online { .. }));
    assert_eq!(devices[1].presence, DevicePresence::Offline);
}

#[tokio::test]
async fn a_long_list_arrives_whole() {
    let (host, phone, _folders) = paired().await;
    let mut all = vec![phone.id()];
    for number in 0..30 {
        let (device, _folder) = another(&host, &format!("{number:0>64}")).await;
        all.push(device.id());
        device.stop().await;
    }

    let devices = phone.devices_of(host.id()).await.unwrap();

    let listed: Vec<EndpointId> = devices.iter().map(|it| it.device.id).collect();
    assert_eq!(listed, all);
}

#[tokio::test]
async fn a_device_invites_another_without_going_to_the_host() {
    let (host, phone, _folders) = paired().await;

    let invitation = phone.invite_to(host.id(), MINUTES, false).await.unwrap();
    assert!(invitation.local_only());
    assert_eq!(invitation.code(), None);
    let (laptop, _folder) = client("Laptop").await;
    laptop.pair(&read(&invitation)).await.unwrap();

    let joined = timeout(SOON, invitation.paired()).await.unwrap().unwrap();
    assert_eq!((joined.id, joined.name.as_str()), (laptop.id(), "Laptop"));
    assert_eq!(names(&host), ["Aning's phone", "Laptop"]);
}

#[tokio::test]
async fn an_invitation_outlasts_the_device_that_asked_for_it() {
    let (host, phone, _folders) = paired().await;
    let dropped = phone.invite_to(host.id(), MINUTES, false).await.unwrap();
    let link = read(&dropped);
    drop(dropped);
    let left = phone.invite_to(host.id(), MINUTES, false).await.unwrap();
    phone.stop().await;

    // Nobody tells this device any more what becomes of it.
    assert_eq!(timeout(SOON, left.paired()).await.unwrap(), None);
    let (laptop, _laptop_folder) = client("Laptop").await;
    laptop.pair(&link).await.unwrap();
    let (tablet, _tablet_folder) = client("Tablet").await;
    tablet.pair(&read(&left)).await.unwrap();
}

#[tokio::test]
async fn a_device_cancels_its_invitation() {
    let (host, phone, _folders) = paired().await;
    let invitation = phone.invite_to(host.id(), MINUTES, false).await.unwrap();

    invitation.cancel();

    assert_eq!(timeout(SOON, invitation.paired()).await.unwrap(), None);
    let (laptop, _folder) = client("Laptop").await;
    laptop.pair(&read(&invitation)).await.unwrap_err();
    // Dropped at once, the host hears of it all the same.
    let dropped = phone.invite_to(host.id(), MINUTES, false).await.unwrap();
    let link = read(&dropped);
    dropped.cancel();
    drop(dropped);
    phone.devices_of(host.id()).await.unwrap();
    laptop.pair(&link).await.unwrap_err();
}

#[tokio::test]
async fn a_host_without_a_discovery_service_has_no_code_for_a_device_either() {
    let (host, phone, _folders) = paired().await;

    let answer = phone.invite_to(host.id(), MINUTES, true).await;

    assert!(
        matches!(answer, Err(ManageError::NoCode(CodeError::NoDiscovery))),
        "{answer:?}"
    );
}

#[tokio::test]
async fn a_device_renames_another() {
    let (host, [phone, laptop], _folders) = managed_by(Management::Everyone).await;
    let too_long = "n".repeat(5000);
    let rename = |id, name| phone.rename_on(host.id(), id, name);

    rename(laptop.id(), " Work laptop ").await.unwrap();

    assert_eq!(names(&host), ["Phone", "Work laptop"]);
    let answer = rename(laptop.id(), &too_long).await;
    assert!(matches!(answer, Err(ManageError::InvalidName)));
    let answer = rename(host.id(), "Nobody").await;
    assert!(matches!(answer, Err(ManageError::UnknownDevice)));
}

#[tokio::test]
async fn a_lost_phone_is_revoked_from_another_device() {
    let (host, [phone, laptop], _folders) = managed_by(Management::Everyone).await;
    let connection = phone.connect(host.id(), APP).await.unwrap();
    let (_, _arrival) = tokio::join!(request(&connection, "hello"), answer_next(&host));
    let mut changes = host.changes();

    let gone = laptop.revoke_on(host.id(), phone.id()).await.unwrap();

    assert_eq!((gone.id, gone.name.as_str()), (phone.id(), "Phone"));
    let closed = timeout(Duration::from_secs(1), connection.closed()).await;
    assert!(matches!(closed, Ok(ConnectionError::ApplicationClosed(_))));
    assert!(timeout(SOON, changes.next()).await.unwrap());
    assert_eq!(names(&host), ["Laptop"]);
    assert!(matches!(
        phone.devices_of(host.id()).await,
        Err(ManageError::NoAnswer(StreamError::NotPaired))
    ));
}

#[tokio::test]
async fn a_device_that_revokes_itself_hears_that_it_is_done() {
    let (host, phone, _folders) = paired().await;
    comes_online(&phone, host.id()).await;

    let gone = phone.revoke_on(host.id(), phone.id()).await.unwrap();

    assert_eq!(gone.id, phone.id());
    assert!(names(&host).is_empty());
    let mut changes = phone.changes();
    timeout(SOON, async {
        while phone.presence(host.id()) != Some(Presence::NotPaired) {
            changes.next().await;
        }
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn a_host_that_nobody_may_manage_refuses_and_nothing_changes() {
    let (host, [phone, laptop], _folders) = managed_by(Management::Nobody).await;
    let before = names(&host);

    not_allowed(phone.devices_of(host.id()).await);
    not_allowed(phone.invite_to(host.id(), MINUTES, false).await);
    not_allowed(phone.rename_on(host.id(), laptop.id(), "Mine").await);
    not_allowed(phone.revoke_on(host.id(), laptop.id()).await);
    not_allowed(phone.revoke_on(host.id(), phone.id()).await);

    assert_eq!(names(&host), before);
    host.rename(laptop.id(), "Its own").await.unwrap();
}

#[tokio::test]
async fn a_host_asks_its_own_rule_before_each_request() {
    let asked = Arc::new(Mutex::new(Vec::new()));
    let rule = {
        let asked = Arc::clone(&asked);
        move |device: &link_core::Device, request: &ManagementRequest| {
            asked.lock().unwrap().push((device.name.clone(), *request));
            device.name == "Laptop" || *request == ManagementRequest::List
        }
    };
    let (host, [phone, laptop], _folders) = managed_by(Management::Ask(Arc::new(rule))).await;

    phone.devices_of(host.id()).await.unwrap();
    not_allowed(phone.revoke_on(host.id(), laptop.id()).await);
    laptop.revoke_on(host.id(), phone.id()).await.unwrap();

    let expected = [
        ("Phone".to_owned(), ManagementRequest::List),
        ("Phone".to_owned(), ManagementRequest::Revoke(laptop.id())),
        ("Laptop".to_owned(), ManagementRequest::Revoke(phone.id())),
    ];
    assert_eq!(*asked.lock().unwrap(), expected);
}

#[tokio::test]
async fn the_messages_are_as_the_reference_has_them() {
    let (host, phone, _folders) = paired().await;
    let id = phone.id().to_string();
    let connection = phone
        .connect(host.id(), b"xshell/link/manage/1")
        .await
        .unwrap();
    // Says one line, ends its side, and returns all lines of the host.
    let say = async |line: Value| -> Vec<Value> {
        let (mut send, mut receive) = connection.open_bi().await.unwrap();
        send.write_all(format!("{line}\n").as_bytes())
            .await
            .unwrap();
        send.finish().unwrap();
        let all = timeout(SOON, receive.read_to_end(100_000)).await.unwrap();
        let all = String::from_utf8(all.unwrap()).unwrap();
        all.lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    };

    let devices = say(json!("devices")).await;
    assert_eq!(devices.len(), 1);
    assert_eq!(devices[0]["device"]["id"], id);
    assert_eq!(devices[0]["device"]["name"], "Aning's phone");
    let rename = json!({ "rename": { "device": id, "name": "Phone" } });
    assert_eq!(say(rename).await, [json!("renamed")]);
    let invited = say(json!({ "invite": { "seconds": 300, "code": false } })).await;
    assert!(invited[0]["invited"]["link"].is_string());
    assert_eq!(invited[0]["invited"]["code"], Value::Null);
    assert_eq!(invited[0]["invited"]["local_only"], true);
    let unknown = json!({ "revoke": { "device": host.id().to_string() } });
    let refused = [json!({ "refused": "unknown_device" })];
    assert_eq!(say(unknown).await, refused);
    let from_later = json!({ "promote": { "device": id } });
    let refused = [json!({ "refused": "not_understood" })];
    assert_eq!(say(from_later).await, refused);

    // Its own end, once it has read the answer, lets the host close the connection.
    let (mut send, receive) = connection.open_bi().await.unwrap();
    let revoke = json!({ "revoke": { "device": id } });
    send.write_all(format!("{revoke}\n").as_bytes())
        .await
        .unwrap();
    let answer = BufReader::new(receive).lines().next_line().await.unwrap();
    let revoked: Value = serde_json::from_str(&answer.unwrap()).unwrap();
    assert_eq!(revoked["revoked"]["name"], "Phone");
    send.finish().unwrap();
    let closed = timeout(Duration::from_secs(1), connection.closed()).await;
    assert!(matches!(closed, Ok(ConnectionError::ApplicationClosed(_))));
}

#[tokio::test]
async fn a_stranger_manages_nothing() {
    let (host, phone, folders) = paired().await;
    phone.stop().await;
    // All that the phone knows of the host, on a device of its own.
    let (stranger, folder) = client("Stranger").await;
    stranger.stop().await;
    drop(stranger);
    let folder = folder.path().join("link");
    fs::copy(
        folders[1].path().join("link/hosts.json"),
        folder.join("hosts.json"),
    )
    .unwrap();
    let stranger = Client::start(client_config(&folder, "Stranger"))
        .await
        .unwrap();

    let answer = stranger.revoke_on(host.id(), phone.id()).await;

    assert!(
        matches!(answer, Err(ManageError::NoAnswer(StreamError::NotPaired))),
        "{answer:?}"
    );
    assert_eq!(host.devices().len(), 1);
    assert!(matches!(
        host.rename(stranger.id(), "x").await,
        Err(ChangeError::UnknownDevice(_))
    ));
}
