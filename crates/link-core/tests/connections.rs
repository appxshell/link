//! Who gets a connection to a host, how long they keep it, and the way it takes.

mod support;

use std::{fs, time::Duration};

use iroh_tickets::{Ticket as _, endpoint::EndpointTicket};
use link_core::{
    Client, ConnectError, ForgetError, Host, NOT_PAIRED, PairingLink, RequestError,
    iroh::{
        RelayMode, SecretKey, TransportAddr,
        endpoint::{Connection, ConnectionError},
    },
};
use support::{
    APP, MINUTES, answer_next, client, client_config, host_config, paired, read, relay, request,
    state_folder,
};
use tokio::time::timeout;

/// Waits until the host closes a connection because it doesn't trust the device.
async fn turned_away(connection: &Connection) {
    let error = timeout(Duration::from_secs(10), connection.closed())
        .await
        .expect("the host closes it at once");
    let not_paired = matches!(
        &error,
        ConnectionError::ApplicationClosed(closed) if closed.error_code == NOT_PAIRED
    );
    assert!(not_paired, "{error:?}");
}

/// `link` with only the relay in it, so that a device has no other way to begin with.
fn by_relay_only(link: &str) -> PairingLink {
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

#[tokio::test]
async fn a_paired_device_is_answered_by_name() {
    let (host, phone, _folders) = paired().await;

    let connection = phone.connect(host.id(), APP).await.unwrap();
    let (reply, arrival) = tokio::join!(request(&connection, "hello"), answer_next(&host));

    assert_eq!(reply, "hello, Aning's phone");
    assert_eq!(arrival.device.id, phone.id());
    assert_eq!(arrival.connection.alpn(), APP);
    assert!(host.devices()[0].last_online.is_some());
}

#[tokio::test]
async fn a_stranger_who_knows_the_host_is_turned_away() {
    let (host, phone, folders) = paired().await;
    phone.stop().await;
    // All that the phone knows of the host, on a device of its own.
    let (_parent, folder) = state_folder();
    drop(
        Client::start(client_config(&folder, "Stranger"))
            .await
            .unwrap(),
    );
    fs::copy(
        folders[1].path().join("link/hosts.json"),
        folder.join("hosts.json"),
    )
    .unwrap();
    let stranger = Client::start(client_config(&folder, "Stranger"))
        .await
        .unwrap();

    let connection = stranger.connect(host.id(), APP).await.unwrap();

    turned_away(&connection).await;
    let arrival = timeout(Duration::from_millis(300), host.accept()).await;
    assert!(arrival.is_err(), "the app heard of it: {arrival:?}");
}

#[tokio::test]
async fn a_revoked_device_loses_its_connections_and_cant_return() {
    let (host, phone, _folders) = paired().await;
    let (laptop, _laptop_folder) = client("Laptop").await;
    let old_link = read(&host.invite(MINUTES).await);
    laptop.pair(&old_link).await.unwrap();
    let phones = phone.connect(host.id(), APP).await.unwrap();
    let _phones_arrival = host.accept().await.unwrap();
    let laptops = laptop.connect(host.id(), APP).await.unwrap();
    let _laptops_arrival = host.accept().await.unwrap();

    let gone = host.revoke(laptop.id()).await.unwrap();

    assert_eq!(gone.name, "Laptop");
    turned_away(&laptops).await;
    let again = laptop.connect(host.id(), APP).await.unwrap();
    turned_away(&again).await;
    laptop.pair(&old_link).await.unwrap_err();
    assert_eq!(phones.close_reason(), None, "the phone is still connected");

    laptop
        .pair(&read(&host.invite(MINUTES).await))
        .await
        .unwrap();
    let _laptops = laptop.connect(host.id(), APP).await.unwrap();
    assert_eq!(host.accept().await.unwrap().device.id, laptop.id());
}

#[tokio::test]
async fn a_host_that_stops_says_so() {
    let (host, phone, _folders) = paired().await;
    let connection = phone.connect(host.id(), APP).await.unwrap();
    let _arrival = host.accept().await.unwrap();

    let (_, error, last) = tokio::join!(
        host.stop(),
        timeout(Duration::from_secs(5), connection.closed()),
        host.accept()
    );

    let error = error.expect("the device hears it at once");
    assert!(
        matches!(error, ConnectionError::ApplicationClosed(_)),
        "{error:?}"
    );
    assert!(last.is_none(), "nothing more arrives");
}

#[tokio::test]
async fn a_client_connects_only_to_hosts_it_has_joined() {
    let (host, phone, folders) = paired().await;
    let other = SecretKey::generate().public();
    assert!(matches!(
        phone.connect(other, APP).await,
        Err(ConnectError::UnknownHost(id)) if id == other
    ));

    let gone = phone.forget(host.id()).await.unwrap();

    assert_eq!(gone.name, "Home computer");
    assert!(matches!(
        phone.connect(host.id(), APP).await,
        Err(ConnectError::UnknownHost(_))
    ));
    assert!(matches!(
        phone.forget(host.id()).await,
        Err(ForgetError::UnknownHost(_))
    ));
    drop(phone);
    let again = Client::start(client_config(&folders[1].path().join("link"), "Phone"))
        .await
        .unwrap();
    assert_eq!(again.hosts(), []);
}

#[tokio::test]
async fn a_relay_is_enough_to_pair_and_talk_and_find_a_restarted_host() {
    let (relay, url) = relay().await;
    let (_host_parent, host_folder) = state_folder();
    let mut on_relay = host_config(&host_folder);
    on_relay.relays = RelayMode::custom([url]);
    let host = Host::start(on_relay.clone()).await.unwrap();
    let (_phone_parent, phone_folder) = state_folder();
    let mut config = client_config(&phone_folder, "Phone");
    // It knows of no relay but the link's.
    config.relays = RelayMode::custom([]);
    let phone = Client::start(config).await.unwrap();

    let invitation = host.invite(MINUTES).await;
    assert!(!invitation.local_only());
    phone.pair(&by_relay_only(invitation.link())).await.unwrap();
    let passed_on = || relay.metrics().server.send_packets_sent.get();
    assert!(passed_on() > 0, "the relay carried the pairing");

    let connection = phone.connect(host.id(), APP).await.unwrap();
    let (reply, _arrival) = tokio::join!(request(&connection, "hello"), answer_next(&host));
    assert_eq!(reply, "hello, Phone");

    // On its new start the host listens on another port, and only the relay is where it was.
    host.stop().await;
    drop(host);
    let host = Host::start(on_relay).await.unwrap();
    host.invite(MINUTES).await;
    let before = passed_on();
    let connection = phone.connect(host.id(), APP).await.unwrap();
    let (reply, _arrival) = tokio::join!(request(&connection, "still here"), answer_next(&host));
    assert_eq!(reply, "still here, Phone");
    assert!(passed_on() > before, "the relay carried the first of it");
}

#[tokio::test]
async fn a_host_that_reaches_no_relay_still_invites() {
    let (_parent, folder) = state_folder();
    let mut config = host_config(&folder);
    // Nothing listens there.
    config.relays = RelayMode::custom(["http://127.0.0.1:9".parse().unwrap()]);
    let host = Host::start(config).await.unwrap();
    let (phone, _phone_folder) = client("Phone").await;

    let invitation = host.invite(MINUTES).await;

    assert!(invitation.local_only());
    phone.pair(&read(&invitation)).await.unwrap();
}

#[tokio::test]
async fn a_request_brings_the_whole_answer() {
    let (host, phone, _folders) = paired().await;

    let (answer, _arrival) =
        tokio::join!(phone.request(host.id(), APP, b"hello"), answer_next(&host));

    assert_eq!(answer.unwrap(), b"hello, Aning's phone");
}

#[tokio::test]
async fn an_answer_that_comes_before_the_whole_message_was_read_counts() {
    let (host, phone, _folders) = paired().await;
    let message = vec![0; 8 * 1024 * 1024];

    let refuse = async {
        let arrival = host.accept().await.unwrap();
        let (mut send, receive) = arrival.connection.accept_bi().await.unwrap();
        // Dropped, it tells the device to send no more.
        drop(receive);
        send.write_all(b"too long").await.unwrap();
        send.finish().unwrap();
        arrival
    };
    let (answer, _arrival) = tokio::join!(phone.request(host.id(), APP, &message), refuse);

    assert_eq!(answer.unwrap(), b"too long");
}

#[tokio::test]
async fn a_request_says_why_it_has_no_answer() {
    let (host, phone, _folders) = paired().await;

    let stranger = SecretKey::generate().public();
    assert!(matches!(
        phone.request(stranger, APP, b"hello").await,
        Err(RequestError::UnknownHost(id)) if id == stranger
    ));
    assert!(matches!(
        phone.request(host.id(), b"xshell/other/1", b"hello").await,
        Err(RequestError::Unreachable(_))
    ));
    let hang_up = async {
        let arrival = host.accept().await.unwrap();
        arrival.connection.accept_bi().await.unwrap();
        arrival.connection.close(7_u32.into(), b"busy");
    };
    let (answer, ()) = tokio::join!(phone.request(host.id(), APP, b"hello"), hang_up);
    assert!(matches!(answer, Err(RequestError::Interrupted(_))));
    let go_on = async {
        let arrival = host.accept().await.unwrap();
        let (mut send, _receive) = arrival.connection.accept_bi().await.unwrap();
        // Ends when the device has had enough.
        while send.write_all(&[0; 64 * 1024]).await.is_ok() {}
    };
    let (answer, ()) = tokio::join!(phone.request(host.id(), APP, b"hello"), go_on);
    assert!(matches!(answer, Err(RequestError::AnswerTooLong)));

    host.revoke(phone.id()).await.unwrap();
    assert!(matches!(
        phone.request(host.id(), APP, b"hello").await,
        Err(RequestError::NotPaired)
    ));
}
