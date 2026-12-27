//! Pairing as a host, its devices and strangers meet it, over real connections in one process.

mod support;

use std::{fs, time::Duration};

use iroh_tickets::{Ticket as _, endpoint::EndpointTicket};
use link_core::{
    Client, Host, InvalidLink, PairError, PairingLink, Platform,
    iroh::{Endpoint, EndpointAddr, RelayMode, endpoint::presets},
};
use support::{MINUTES, client, client_config, host, host_config, read, state_folder};

/// The secret and the address in a link, by the format in `docs/reference/pairing.md`.
fn open_ticket(link: &str) -> ([u8; 16], EndpointAddr) {
    let (_, ticket) = link.split_once('#').unwrap();
    let digits = ticket.strip_prefix("link1").unwrap().to_ascii_uppercase();
    let bytes = data_encoding::BASE32_NOPAD
        .decode(digits.as_bytes())
        .unwrap();
    let (secret, host) = bytes.split_first_chunk().unwrap();
    (*secret, EndpointTicket::decode_bytes(host).unwrap().into())
}

/// Sends `request` to a host's pairing protocol, as any program could, and returns what comes back.
async fn say(host: EndpointAddr, request: &str) -> Result<String, String> {
    let endpoint = Endpoint::builder(presets::Minimal)
        .relay_mode(RelayMode::Disabled)
        .bind()
        .await
        .unwrap();
    let connection = endpoint.connect(host, b"xshell/link/pair/1").await.unwrap();
    let (mut send, mut receive) = connection.open_bi().await.unwrap();
    let _ = send.write_all(request.as_bytes()).await;
    let _ = send.finish();
    let answer = receive.read_to_end(1024).await;
    connection.close(0u32.into(), b"done");
    endpoint.close().await;
    answer
        .map(|bytes| String::from_utf8(bytes).unwrap())
        .map_err(|error| error.to_string())
}

#[tokio::test]
async fn a_device_joins_a_host_with_its_link() {
    let (host, _host_folder) = host().await;
    let (phone, _phone_folder) = client("  Aning's phone ").await;
    let invitation = host.invite(MINUTES).await;
    assert!(invitation.link().starts_with("https://app.example/pair#"));
    assert!(invitation.local_only(), "this host has no relay");

    let link = read(&invitation);
    assert_eq!(link.host_id(), host.id());
    let joined = phone.pair(&link).await.unwrap();

    assert_eq!(joined.id, host.id());
    assert_eq!(joined.name, "Home computer");
    assert_eq!(phone.hosts(), [joined]);
    let [device] = &host.devices()[..] else {
        panic!("one device, not {:?}", host.devices());
    };
    assert_eq!(device.id, phone.id());
    assert_eq!(device.name, "Aning's phone");
    assert_ne!(device.platform, Platform::Unknown);
    assert_eq!(device.last_online, None);
    assert_eq!(invitation.paired().await.as_ref(), Some(device));
}

#[tokio::test]
async fn both_sides_remember_each_other_after_a_restart() {
    let (_host_parent, host_folder) = state_folder();
    let (_phone_parent, phone_folder) = state_folder();
    let host = Host::start(host_config(&host_folder)).await.unwrap();
    let phone = Client::start(client_config(&phone_folder, "Phone"))
        .await
        .unwrap();
    phone
        .pair(&read(&host.invite(MINUTES).await))
        .await
        .unwrap();
    // Not what each keeps up to date by itself: when the other was last there, and where.
    let trusted = |host: &Host| host.devices().into_iter().map(|d| (d.id, d.name, d.joined));
    let joined = |phone: &Client| phone.hosts().into_iter().map(|h| (h.id, h.name, h.joined));
    let devices: Vec<_> = trusted(&host).collect();
    let hosts: Vec<_> = joined(&phone).collect();
    host.stop().await;
    phone.stop().await;
    drop((host, phone));

    let host = Host::start(host_config(&host_folder)).await.unwrap();
    let phone = Client::start(client_config(&phone_folder, "Phone"))
        .await
        .unwrap();

    assert!(trusted(&host).eq(devices));
    assert!(joined(&phone).eq(hosts));
}

#[tokio::test]
async fn a_link_lets_one_device_in() {
    let (host, _host_folder) = host().await;
    let (phone, _phone_folder) = client("Phone").await;
    let (other, _other_folder) = client("Other phone").await;
    let link = read(&host.invite(MINUTES).await);
    phone.pair(&link).await.unwrap();

    let refused = other.pair(&link).await.unwrap_err();

    assert!(matches!(refused, PairError::Used));
    assert_eq!(refused.to_string(), "this invitation has already been used");
    assert_eq!(other.hosts(), []);
    assert_eq!(host.devices().len(), 1);
}

#[tokio::test]
async fn devices_that_race_for_a_link_dont_both_get_in() {
    let (host, _host_folder) = host().await;
    let (one, _one_folder) = client("One").await;
    let (two, _two_folder) = client("Two").await;
    let link = read(&host.invite(MINUTES).await);

    let (first, second) = tokio::join!(one.pair(&link), two.pair(&link));

    assert_ne!(first.is_ok(), second.is_ok(), "{first:?}, {second:?}");
    assert_eq!(host.devices().len(), 1);
}

#[tokio::test]
async fn a_device_that_missed_the_answer_can_ask_again() {
    let (host, _host_folder) = host().await;
    let (phone, _phone_folder) = client("Phone").await;
    let link = read(&host.invite(MINUTES).await);

    phone.pair(&link).await.unwrap();
    phone.pair(&link).await.unwrap();

    assert_eq!(host.devices().len(), 1);
    assert_eq!(phone.hosts().len(), 1);
}

#[tokio::test]
async fn pairing_again_replaces_the_device() {
    let (host, _host_folder) = host().await;
    let (_parent, folder) = state_folder();
    for name in ["Old name", "New name"] {
        let phone = Client::start(client_config(&folder, name)).await.unwrap();
        phone
            .pair(&read(&host.invite(MINUTES).await))
            .await
            .unwrap();
        phone.stop().await;
    }

    let names: Vec<_> = host.devices().into_iter().map(|d| d.name).collect();
    assert_eq!(names, ["New name"]);
}

#[tokio::test]
async fn an_expired_link_lets_nobody_in() {
    let (host, _host_folder) = host().await;
    let (phone, _phone_folder) = client("Phone").await;
    let invitation = host.invite(Duration::from_millis(100)).await;

    assert_eq!(invitation.paired().await, None);
    let refused = phone.pair(&read(&invitation)).await;

    assert!(matches!(refused, Err(PairError::Expired)), "{refused:?}");
    assert_eq!(host.devices(), []);
}

#[tokio::test]
async fn an_invitation_lasts_an_hour_at_most() {
    let (host, _host_folder) = host().await;

    let invitation = host.invite(Duration::from_secs(24 * 60 * 60)).await;

    let left = invitation.expires().elapsed().unwrap_err().duration();
    assert!(left <= Duration::from_secs(60 * 60), "{left:?}");
}

#[tokio::test]
async fn a_cancelled_link_lets_nobody_in() {
    let (host, _host_folder) = host().await;
    let (phone, _phone_folder) = client("Phone").await;
    let invitation = host.invite(MINUTES).await;
    let still_open = host.invite(MINUTES).await;
    let link = read(&invitation);
    invitation.cancel();

    let refused = phone.pair(&link).await;

    assert!(matches!(refused, Err(PairError::Unknown)), "{refused:?}");
    phone.pair(&read(&still_open)).await.unwrap();
}

#[tokio::test]
async fn waiting_for_a_device_ends_with_the_host() {
    let (host, _host_folder) = host().await;
    let invitation = host.invite(MINUTES).await;

    let (device, ()) = tokio::join!(invitation.paired(), host.stop());

    assert_eq!(device, None);
}

#[tokio::test]
async fn a_pairing_that_isnt_saved_doesnt_count() {
    let (_parent, folder) = state_folder();
    let host = Host::start(host_config(&folder)).await.unwrap();
    let (phone, _phone_folder) = client("Phone").await;
    let link = read(&host.invite(MINUTES).await);
    // A folder where the new roster is to be written first.
    let in_the_way = folder.join("roster.json.new");
    fs::create_dir(&in_the_way).unwrap();

    let refused = phone.pair(&link).await;
    assert!(matches!(refused, Err(PairError::HostFailed)), "{refused:?}");
    assert_eq!(host.devices(), []);
    assert_eq!(phone.hosts(), []);

    fs::remove_dir(&in_the_way).unwrap();
    phone.pair(&link).await.unwrap();
    assert_eq!(host.devices().len(), 1);
}

#[tokio::test]
async fn a_host_that_is_gone_is_unreachable() {
    let (host, _host_folder) = host().await;
    let (phone, _phone_folder) = client("Phone").await;
    let link = read(&host.invite(MINUTES).await);
    host.stop().await;

    let refused = phone.pair(&link).await;

    assert!(
        matches!(refused, Err(PairError::Unreachable(_))),
        "{refused:?}"
    );
}

#[tokio::test]
async fn a_link_reads_however_it_was_copied() {
    let (host, _host_folder) = host().await;
    let invitation = host.invite(MINUTES).await;
    let link = invitation.link();
    let (_, ticket) = link.split_once('#').unwrap();
    let (start, end) = link.split_at(60);

    for text in [
        link,
        ticket,
        &format!("  {link}\n"),
        &format!("{start}\r\n  {end}"),
    ] {
        let read: PairingLink = text.parse().unwrap();
        assert_eq!(read.host_id(), host.id(), "{text:?}");
    }
}

#[test]
fn other_text_is_no_link() {
    for text in [
        "",
        "hello",
        "https://app.example/pair",
        "https://app.example/pair#",
        "https://app.example/pair#link1",
        "https://app.example/pair#link1aaaa",
        "https://app.example/pair#link2aaaa",
    ] {
        assert_eq!(text.parse::<PairingLink>().unwrap_err(), InvalidLink);
    }
}

#[tokio::test]
async fn a_host_without_a_page_gives_the_ticket_alone() {
    let (_parent, folder) = state_folder();
    let mut config = host_config(&folder);
    config.pairing_page = None;
    let host = Host::start(config).await.unwrap();
    let (phone, _phone_folder) = client("Phone").await;

    let invitation = host.invite(MINUTES).await;

    assert!(invitation.link().starts_with("link1"));
    phone.pair(&read(&invitation)).await.unwrap();
}

#[tokio::test]
async fn the_protocol_is_as_documented() {
    let (host, _host_folder) = host().await;
    let invitation = host.invite(MINUTES).await;
    let (secret, address) = open_ticket(invitation.link());
    let secret = data_encoding::HEXLOWER.encode(&secret);
    let request = |secret: &str, name: &str, platform: &str| {
        format!(
            r#"{{ "secret": "{secret}", "name": "{name}", "platform": "{platform}", "later": 1 }}"#
        )
    };

    let guess = request("9f86d081884c7d659a2feaa0c55ad015", "Phone", "ios");
    let answer = say(address.clone(), &guess).await;
    assert_eq!(answer.unwrap(), r#"{"refused":"unknown"}"#);

    let answer = say(address.clone(), &request(&secret, r"\u001b[2J", "ios")).await;
    assert_eq!(answer.unwrap(), r#"{"refused":"name"}"#);

    let long = "x".repeat(2000);
    say(address.clone(), &request(&secret, &long, "ios"))
        .await
        .unwrap_err();
    say(address.clone(), "not JSON").await.unwrap_err();
    assert_eq!(host.devices(), []);

    // None of that has used the invitation up.
    let answer = say(address.clone(), &request(&secret, "Phone", "fridge")).await;
    assert_eq!(answer.unwrap(), r#"{"paired":{"host":"Home computer"}}"#);
    assert_eq!(host.devices()[0].platform, Platform::Unknown);

    let answer = say(address, &request(&secret, "Other", "ios")).await;
    assert_eq!(answer.unwrap(), r#"{"refused":"used"}"#);
}

#[tokio::test]
async fn secrets_stay_out_of_debug_text() {
    let (host, _host_folder) = host().await;
    let invitation = host.invite(MINUTES).await;
    let (secret, _) = open_ticket(invitation.link());
    let (_, ticket) = invitation.link().split_once('#').unwrap();

    let text = format!("{invitation:?} {:?}", read(&invitation));

    assert!(!text.contains(ticket));
    assert!(!text.contains(&data_encoding::HEXLOWER.encode(&secret)));
    assert!(!text.contains(&format!("{secret:?}")));
}
