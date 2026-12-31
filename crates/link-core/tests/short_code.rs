//! Pairing by short code, as the person at each side, strangers and the discovery service meet it. Strangers follow
//! `docs/reference/short-code.md`, and so check it too.

#[path = "support/discovery_service.rs"]
mod discovery_service;
mod support;

use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use data_encoding::HEXLOWER;
use discovery_service::{DiscoveryService, Records};
use iroh_dns::pkarr::SignedPacket;
use iroh_relay::server::Server;
use link_core::{
    Client, CodeError, FindError, Host, InvalidCode, PairError, ShortCode, StartError,
    iroh::{
        Endpoint, EndpointAddr, EndpointId, RelayMode, RelayUrl, SecretKey,
        endpoint::{Connection, RecvStream, SendStream, presets},
    },
};
use serde_json::{Value, json};
use spake2::{Ed25519Group, Identity, Password, Spake2};
use support::{
    MINUTES, answer_next, client_config, comes_online, host_config, phone_without_relay, read,
    relay, state_folder,
};
use tempfile::TempDir;
use tokio::{
    io::{AsyncBufReadExt, BufReader, Lines},
    time::{sleep, timeout},
};

const CODE: &[u8] = b"xshell/link/code/1";

/// A relay, a discovery service and a host that uses both.
struct Site {
    service: DiscoveryService,
    host: Host,
    relay: RelayUrl,
    _relay: Server,
    _folder: TempDir,
}

impl Site {
    async fn new() -> Self {
        Self::with(DiscoveryService::start().await).await
    }

    async fn with(service: DiscoveryService) -> Self {
        let (server, relay) = relay().await;
        let (parent, folder) = state_folder();
        let mut config = host_config(&folder);
        config.relays = RelayMode::custom([relay.clone()]);
        config.discovery = Some(service.address.clone());
        Self {
            service,
            host: Host::start(config).await.unwrap(),
            relay,
            _relay: server,
            _folder: parent,
        }
    }

    /// A device that knows the discovery service, and no relay.
    async fn device(&self, name: &str) -> (Client, TempDir) {
        let (parent, folder) = state_folder();
        let mut config = client_config(&folder, name);
        config.relays = RelayMode::custom([]);
        config.discovery = Some(self.service.address.clone());
        (Client::start(config).await.unwrap(), parent)
    }

    /// The host's word for the code, as anyone can read it.
    fn word(&self, digits: &str) -> Word {
        let places = places(&digits[..4]);
        let found = places.iter().find_map(|place| {
            let key = place.public();
            let record = self.service.records.get(&key.to_z32())?;
            Some(Word::read(place, &record))
        });
        found.expect("the host has left word")
    }
}

/// `code` with its last digit changed by `by`.
fn off_by(code: &str, by: u8) -> ShortCode {
    let (start, last) = code.split_at(code.len() - 1);
    let last = (last.parse::<u8>().unwrap() + by) % 10;
    format!("{start}{last}").parse().unwrap()
}

/// The places of the first four digits: of this hour, the last and the next.
fn places(digits: &str) -> [SecretKey; 3] {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    let hour = now.as_secs() / 3600;
    [hour, hour - 1, hour + 1].map(|hour| place(digits, hour))
}

fn place(digits: &str, hour: u64) -> SecretKey {
    let place = [digits.as_bytes(), &hour.to_be_bytes()].concat();
    let context = "link.xshell 2026-12-29 short code place";
    SecretKey::from_bytes(&blake3::derive_key(context, &place))
}

/// What a host leaves in the discovery service.
struct Word {
    id: EndpointId,
    relay: RelayUrl,
}

impl Word {
    fn read(place: &SecretKey, record: &[u8]) -> Self {
        let record = SignedPacket::from_relay_payload(&place.public(), record).unwrap();
        let all = record.all_txt_records();
        let [(name, id), (same, relay)] = &all[..] else {
            panic!("two records, not {all:?}");
        };
        assert_eq!((name.as_str(), same.as_str()), ("_link", "_link"));
        Self {
            id: id.strip_prefix("id=").unwrap().parse().unwrap(),
            relay: relay.strip_prefix("relay=").unwrap().parse().unwrap(),
        }
    }

    /// The record of it, as from `ahead` later than now.
    fn write(&self, place: &SecretKey, ahead: Duration) -> Vec<u8> {
        let texts = [format!("id={}", self.id), format!("relay={}", self.relay)];
        let record = SignedPacket::from_txt_strings(place, "_link", texts, 30).unwrap();
        let said = record.encoded_packet();
        let date = record.timestamp().as_micros() + ahead.as_micros() as u64;
        let mut signed = format!("3:seqi{date}e1:v{}:", said.len()).into_bytes();
        signed.extend(said);
        let signature = place.sign(&signed).to_bytes();
        [&signature[..], &date.to_be_bytes(), said].concat()
    }

    fn address(&self) -> EndpointAddr {
        EndpointAddr::new(self.id).with_relay_url(self.relay.clone())
    }
}

/// An endpoint of a stranger's, on `relay` and on this computer's own addresses.
async fn stranger(relay: &RelayUrl) -> Endpoint {
    let endpoint = Endpoint::builder(presets::Minimal)
        .relay_mode(RelayMode::custom([relay.clone()]))
        .alpns(vec![CODE.to_vec()])
        .bind()
        .await
        .unwrap();
    endpoint.online().await;
    endpoint
}

/// One end of the protocol, by hand.
struct Talk {
    connection: Connection,
    send: SendStream,
    lines: Lines<BufReader<RecvStream>>,
}

impl Talk {
    fn new(connection: Connection, (send, receive): (SendStream, RecvStream)) -> Self {
        Self {
            connection,
            send,
            lines: BufReader::new(receive).lines(),
        }
    }

    async fn with_host(endpoint: &Endpoint, host: EndpointAddr) -> Self {
        let connection = endpoint.connect(host, CODE).await.unwrap();
        let streams = connection.open_bi().await.unwrap();
        Self::new(connection, streams)
    }

    async fn say(&mut self, line: &Value) {
        let line = format!("{line}\n");
        self.send.write_all(line.as_bytes()).await.unwrap();
    }

    async fn hear(&mut self) -> Value {
        let line = self.lines.next_line().await.unwrap().unwrap();
        serde_json::from_str(&line).unwrap()
    }

    /// Goes through the proof as a device with this secret, and returns what the host makes of it.
    async fn prove(&mut self, device: EndpointId, secret: &str) -> (Value, String) {
        let host = self.connection.remote_id();
        let (pake, opening) = Spake2::<Ed25519Group>::start_a(
            &Password::new(secret),
            &Identity::new(device.as_bytes()),
            &Identity::new(host.as_bytes()),
        );
        self.say(&json!({ "opening": HEXLOWER.encode(&opening) }))
            .await;
        let answer = self.hear().await;
        let theirs = HEXLOWER
            .decode(answer["opening"].as_str().unwrap().as_bytes())
            .unwrap();
        let key: [u8; 32] = pake.finish(&theirs).unwrap().try_into().unwrap();
        let proof = |of: &[u8]| {
            let said = [of, device.as_bytes(), host.as_bytes(), &opening, &theirs].concat();
            blake3::keyed_hash(&key, &said).to_hex().to_string()
        };
        self.say(&json!({ "proof": proof(b"device") })).await;
        (self.hear().await, proof(b"host"))
    }
}

#[tokio::test]
async fn a_person_types_the_code_sees_the_name_and_joins() {
    let site = Site::new().await;
    let (phone, _folder) = site.device("Aning's phone").await;
    let invitation = site.host.invite_with_code(MINUTES).await.unwrap();
    assert!(!invitation.local_only());
    let code = invitation.code().unwrap();
    let groups: Vec<_> = code.split(' ').map(str::len).collect();
    assert_eq!(groups, [4, 4, 4], "{code}");

    let found = phone.find(&code.parse().unwrap()).await.unwrap();
    assert_eq!(found.name(), "Home computer");
    assert_eq!(site.host.devices(), [], "nothing before the person's yes");
    assert_eq!(phone.hosts(), []);
    // No.
    drop(found);

    let found = phone.find(&code.parse().unwrap()).await.unwrap();
    let joined = found.join().await.unwrap();

    assert_eq!(
        (joined.id, &*joined.name),
        (site.host.id(), "Home computer")
    );
    assert_eq!(phone.hosts(), [joined]);
    let device = invitation.paired().await.unwrap();
    assert_eq!((device.id, &*device.name), (phone.id(), "Aning's phone"));
    assert_eq!(site.host.devices(), [device]);
    assert!(!invitation.code_voided().await);
    comes_online(&phone, site.host.id()).await;
    let (answer, _arrival) = tokio::join!(
        support::ask(&phone, site.host.id(), support::APP, b"hello"),
        answer_next(&site.host),
    );
    assert_eq!(answer.unwrap(), b"hello, Aning's phone");
}

#[tokio::test]
async fn the_code_and_the_link_are_one_invitation() {
    let site = Site::new().await;
    let (phone, _phone_folder) = site.device("Phone").await;
    let (other, _other_folder) = site.device("Other phone").await;
    let by_link = site.host.invite_with_code(MINUTES).await.unwrap();
    let by_code = site.host.invite_with_code(MINUTES).await.unwrap();
    let code = |invitation: &link_core::Invitation| invitation.code().unwrap().parse().unwrap();

    phone.pair(&read(&by_link)).await.unwrap();
    let refused = other.find(&code(&by_link)).await;
    assert!(matches!(refused, Err(FindError::Used)), "{refused:?}");

    // Both have typed it, and one is quicker to say yes.
    let slow = other.find(&code(&by_code)).await.unwrap();
    let quick = phone.find(&code(&by_code)).await.unwrap();
    quick.join().await.unwrap();
    let refused = slow.join().await;
    assert!(matches!(refused, Err(PairError::Used)), "{refused:?}");
    let refused = other.pair(&read(&by_code)).await;
    assert!(matches!(refused, Err(PairError::Used)), "{refused:?}");

    // As after an answer that was lost.
    let again = phone.find(&code(&by_code)).await.unwrap();
    again.join().await.unwrap();
    assert_eq!(site.host.devices().len(), 1);
}

#[tokio::test]
async fn the_third_wrong_code_voids_it_and_the_link_still_works() {
    let site = Site::new().await;
    let (phone, _folder) = site.device("Phone").await;
    let invitation = site.host.invite_with_code(MINUTES).await.unwrap();
    let code = invitation.code().unwrap();

    for by in [1, 2] {
        let refused = phone.find(&off_by(code, by)).await;
        assert!(matches!(refused, Err(FindError::Wrong)), "{refused:?}");
        phone.find(&code.parse().unwrap()).await.unwrap();
    }
    let refused = phone.find(&off_by(code, 3)).await;
    assert!(matches!(refused, Err(FindError::Void)), "{refused:?}");
    assert!(invitation.code_voided().await);
    let refused = phone.find(&code.parse().unwrap()).await;

    assert!(matches!(refused, Err(FindError::Void)), "{refused:?}");
    assert_eq!(site.host.devices(), []);
    phone.pair(&read(&invitation)).await.unwrap();
}

#[tokio::test]
async fn many_tries_at_once_are_still_three() {
    let site = Site::new().await;
    let invitation = site.host.invite_with_code(MINUTES).await.unwrap();
    let digits = invitation.code().unwrap().replace(' ', "");
    let word = site.word(&digits);
    let endpoint = stranger(&site.relay).await;

    // All have their opening before the first proves anything.
    let mut talks = Vec::new();
    for _ in 0..8 {
        talks.push(Talk::with_host(&endpoint, word.address()).await);
    }
    let me = endpoint.id();
    let mut tries = tokio::task::JoinSet::new();
    for (number, mut talk) in talks.into_iter().enumerate() {
        let wrong = format!(
            "{number}{}",
            &off_by(&digits, 1).to_string().replace(' ', "")[5..]
        );
        tries.spawn(async move { talk.prove(me, &wrong).await.0 });
    }
    let answers = tries.join_all().await;

    let wrong = answers
        .iter()
        .filter(|&answer| *answer == json!({ "refused": "wrong" }));
    assert_eq!(wrong.count(), 2, "{answers:?}");
    let void = answers
        .iter()
        .filter(|&answer| *answer == json!({ "refused": "void" }));
    assert_eq!(void.count(), 6, "{answers:?}");
}

#[tokio::test]
async fn the_protocol_is_as_documented() {
    let site = Site::new().await;
    let invitation = site.host.invite_with_code(MINUTES).await.unwrap();
    let digits = invitation.code().unwrap().replace(' ', "");
    let word = site.word(&digits);
    assert_eq!(word.relay, site.relay);
    assert_ne!(word.id, site.host.id(), "nobody learns whose code it is");
    let endpoint = stranger(&site.relay).await;

    // Whoever leaves without a proof has used no try.
    for _ in 0..4 {
        let mut talk = Talk::with_host(&endpoint, word.address()).await;
        talk.say(&json!({ "opening": "42".repeat(33) })).await;
        talk.connection.closed().await;
    }
    let mut talk = Talk::with_host(&endpoint, word.address()).await;
    let (proven, proof) = talk.prove(endpoint.id(), &digits[4..]).await;
    assert_eq!(
        proven,
        json!({ "proven": { "proof": proof, "host": "Home computer" } })
    );
    talk.say(&json!({ "join": { "name": "\u{1b}[2J", "platform": "ios" } }))
        .await;
    assert_eq!(talk.hear().await, json!({ "refused": "name" }));
    talk.say(&json!({ "join": { "name": "Phone", "platform": "ios", "later": 1 } }))
        .await;
    let paired = talk.hear().await;

    let address = paired["paired"]["address"].as_str().unwrap();
    let ticket: iroh_tickets::endpoint::EndpointTicket = address.parse().unwrap();
    assert_eq!(ticket.endpoint_addr().id, site.host.id());
    assert_eq!(site.host.devices()[0].id, endpoint.id());
}

#[tokio::test]
async fn a_man_in_the_middle_gets_nowhere() {
    let site = Site::new().await;
    let (phone, _folder) = site.device("Phone").await;
    let invitation = site.host.invite_with_code(MINUTES).await.unwrap();
    let digits = invitation.code().unwrap().replace(' ', "");
    let real = site.word(&digits);
    let middle = stranger(&site.relay).await;
    // They take the host's place, and pass on all that the two say.
    let mine = Word {
        id: middle.id(),
        relay: site.relay.clone(),
    };
    let [now, ..] = places(&digits[..4]);
    let record = mine.write(&now, Duration::from_secs(1));
    site.service.records.put(&now.public().to_z32(), record);
    let passing_on = tokio::spawn(async move {
        let device = middle.accept().await.unwrap().await.unwrap();
        let streams = device.accept_bi().await.unwrap();
        let mut device = Talk::new(device, streams);
        let mut host = Talk::with_host(&middle, real.address()).await;
        for _ in 0..2 {
            host.say(&device.hear().await).await;
            device.say(&host.hear().await).await;
        }
        device.connection.closed().await;
        middle
    });

    let refused = phone.find(&digits.parse().unwrap()).await;

    assert!(matches!(refused, Err(FindError::Wrong)), "{refused:?}");
    passing_on.await.unwrap();
    assert_eq!(site.host.devices(), []);
}

#[tokio::test]
async fn a_stranger_who_poses_as_the_host_is_found_out() {
    let site = Site::new().await;
    let (phone, _folder) = site.device("Phone").await;
    let poser = stranger(&site.relay).await;
    let word = Word {
        id: poser.id(),
        relay: site.relay.clone(),
    };
    let [now, ..] = places("4821");
    let record = word.write(&now, Duration::ZERO);
    site.service.records.put(&now.public().to_z32(), record);
    let posing = tokio::spawn(async move {
        let device = poser.accept().await.unwrap().await.unwrap();
        let streams = device.accept_bi().await.unwrap();
        let mut talk = Talk::new(device, streams);
        talk.hear().await;
        let (_, opening) = Spake2::<Ed25519Group>::start_b(
            &Password::new("00000000"),
            &Identity::new(talk.connection.remote_id().as_bytes()),
            &Identity::new(poser.id().as_bytes()),
        );
        talk.say(&json!({ "opening": HEXLOWER.encode(&opening) }))
            .await;
        talk.hear().await;
        // It can't know the right one, and says that all is well.
        let proven = json!({ "proof": "00".repeat(32), "host": "Home computer" });
        talk.say(&json!({ "proven": proven })).await;
        talk.connection.closed().await;
    });

    let refused = phone.find(&"4821 5932 0718".parse().unwrap()).await;

    assert!(matches!(refused, Err(FindError::Wrong)), "{refused:?}");
    posing.await.unwrap();
}

#[tokio::test]
async fn a_place_that_a_stranger_holds_isnt_used() {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    let hour = now.as_secs() / 3600;
    let keys: HashMap<String, SecretKey> = [hour - 1, hour, hour + 1]
        .into_iter()
        .flat_map(|hour| (0..10_000).map(move |digits| place(&format!("{digits:04}"), hour)))
        .map(|key| (key.public().to_z32(), key))
        .collect();
    let someone = Word {
        id: SecretKey::generate().public(),
        relay: "https://relay.example/".parse().unwrap(),
    };
    // One is there before the host looks, and one writes in the moment between its look and its word.
    let held = Arc::new(Mutex::new(Vec::<(&str, String)>::new()));
    let holding = Arc::clone(&held);
    let service = DiscoveryService::start_with(Arc::new(
        move |records: &Records, method: &str, key: &str| {
            let mut held = holding.lock().unwrap();
            let how = ["GET", "PUT"].into_iter().find(|how| *how == method);
            if let Some(how) = how
                && held.iter().all(|(taken, _)| *taken != how)
            {
                let year = Duration::from_secs(365 * 24 * 60 * 60);
                records.put(key, someone.write(&keys[key], year));
                held.push((how, key.to_owned()));
            }
            false
        },
    ))
    .await;
    let site = Site::with(service).await;
    let (phone, _folder) = site.device("Phone").await;

    let invitation = site.host.invite_with_code(MINUTES).await.unwrap();

    let code = invitation.code().unwrap();
    let held = held.lock().unwrap().clone();
    assert_eq!(held.len(), 2, "{held:?}");
    for place in places(&code[..4]) {
        let key = place.public().to_z32();
        assert!(held.iter().all(|(_, taken)| *taken != key));
    }
    let found = phone.find(&code.parse().unwrap()).await.unwrap();
    found.join().await.unwrap();
}

#[tokio::test]
async fn a_host_waits_when_it_has_asked_for_many_codes() {
    let puts = AtomicUsize::new(0);
    let service =
        DiscoveryService::start_with(Arc::new(move |_: &Records, method: &str, _: &str| {
            method == "PUT" && puts.fetch_add(1, Ordering::Relaxed) == 0
        }))
        .await;
    let site = Site::with(service).await;
    let (phone, _folder) = site.device("Phone").await;

    let invitation = site.host.invite_with_code(MINUTES).await.unwrap();

    phone
        .find(&invitation.code().unwrap().parse().unwrap())
        .await
        .unwrap();
}

#[tokio::test]
async fn a_stranger_without_the_code_learns_no_address_of_the_host() {
    let site = Site::new().await;
    let invitation = site.host.invite_with_code(MINUTES).await.unwrap();
    let digits = invitation.code().unwrap().replace(' ', "");
    let endpoint = stranger(&site.relay).await;

    // On the same computer a direct path would open at once, as it does to the host's own identity.
    let connection = endpoint
        .connect(site.word(&digits).address(), CODE)
        .await
        .unwrap();
    let mut paths = connection.paths();
    for _ in 0..30 {
        assert!(paths.iter().all(|path| path.is_relay()), "{paths:?}");
        sleep(Duration::from_millis(100)).await;
        paths = connection.paths();
    }
    let known = endpoint.remote_info(connection.remote_id()).await.unwrap();
    let direct = known.addrs().filter(|known| known.addr().is_ip()).count();
    assert_eq!(direct, 0, "{known:?}");
}

#[tokio::test]
async fn the_link_pairs_while_the_discovery_service_is_down() {
    let site = Site::new().await;
    let (phone, _folder) = site.device("Phone").await;
    let Site {
        service,
        host,
        _relay: relay,
        _folder: host_folder,
        ..
    } = site;
    drop(service);

    let refused = host.invite_with_code(MINUTES).await;
    assert!(
        matches!(refused, Err(CodeError::DiscoveryUnreachable(_))),
        "{refused:?}"
    );
    let refused = phone.find(&"4821 5932 0718".parse().unwrap()).await;
    assert!(
        matches!(refused, Err(FindError::DiscoveryUnreachable(_))),
        "{refused:?}"
    );
    phone
        .pair(&read(&host.invite(MINUTES).await))
        .await
        .unwrap();
    drop((relay, host_folder));
}

#[tokio::test]
async fn a_host_that_can_give_no_code_says_why() {
    let service = DiscoveryService::start().await;
    let (_parent, folder) = state_folder();
    let mut config = host_config(&folder);
    config.discovery = Some(service.address.clone());
    let host = Host::start(config).await.unwrap();
    let refused = host.invite_with_code(MINUTES).await;
    assert!(matches!(refused, Err(CodeError::NoRelay)), "{refused:?}");

    let (host, _host_folder) = support::host().await;
    let refused = host.invite_with_code(MINUTES).await;
    assert!(
        matches!(refused, Err(CodeError::NoDiscovery)),
        "{refused:?}"
    );
    let (phone, _phone_folder) = phone_without_relay().await;
    let refused = phone.find(&"4821 5932 0718".parse().unwrap()).await;
    assert!(
        matches!(refused, Err(FindError::NoDiscovery)),
        "{refused:?}"
    );
}

#[tokio::test]
async fn a_discovery_service_has_a_web_address() {
    for address in [
        "",
        "dns.example.com",
        "ftp://dns.example.com",
        "https://dns.example.com/?a",
    ] {
        let (_parent, folder) = state_folder();
        let mut config = host_config(&folder);
        config.discovery = Some(address.to_owned());
        let refused = Host::start(config).await;
        assert!(
            matches!(refused, Err(StartError::InvalidDiscovery(_))),
            "{refused:?}"
        );
        let mut config = client_config(&folder, "Phone");
        config.discovery = Some(address.to_owned());
        let refused = Client::start(config).await;
        assert!(
            matches!(refused, Err(StartError::InvalidDiscovery(_))),
            "{refused:?}"
        );
    }
}

#[tokio::test]
async fn a_code_that_nobody_shows_finds_nothing() {
    let site = Site::new().await;
    let (phone, _folder) = site.device("Phone").await;

    let refused = phone.find(&"4821 5932 0718".parse().unwrap()).await;

    assert!(matches!(refused, Err(FindError::NotFound)), "{refused:?}");
}

#[tokio::test]
async fn a_code_ends_with_its_invitation() {
    let site = Site::new().await;
    let (phone, _folder) = site.device("Phone").await;
    let brief = Duration::from_secs(5);
    let expiring = site.host.invite_with_code(brief).await.unwrap();
    let cancelled = site.host.invite_with_code(MINUTES).await.unwrap();
    let code = |invitation: &link_core::Invitation| invitation.code().unwrap().parse().unwrap();
    let undecided = phone.find(&code(&expiring)).await.unwrap();
    let too_slow = phone.find(&code(&cancelled)).await.unwrap();

    cancelled.cancel();
    assert!(!expiring.code_voided().await, "it was only too late");

    for found in [undecided, too_slow] {
        let refused = found.join().await;
        assert!(matches!(refused, Err(PairError::Expired)), "{refused:?}");
    }
    assert_eq!(site.host.devices(), []);
}

#[tokio::test]
async fn a_code_lasts_ten_minutes_at_most() {
    let site = Site::new().await;
    let day = Duration::from_secs(24 * 60 * 60);

    let invitation = site.host.invite_with_code(day).await.unwrap();

    let left = invitation.expires().elapsed().unwrap_err().duration();
    assert!(left <= Duration::from_secs(10 * 60), "{left:?}");
}

#[tokio::test]
async fn clocks_may_be_off_by_less_than_an_hour() {
    let site = Site::new().await;
    let (phone, _folder) = site.device("Phone").await;
    let invitation = site.host.invite_with_code(MINUTES).await.unwrap();
    let digits = invitation.code().unwrap().replace(' ', "");
    let word = site.word(&digits);

    // As the host says it when its clock is in the hour before this device's, or in the one after.
    let [now, before, after] = places(&digits[..4]).map(|place| (place.public().to_z32(), place));
    let mut taken_from = now.0;
    for (key, place) in [before, after] {
        site.service.records.remove(&taken_from);
        let record = word.write(&place, Duration::ZERO);
        site.service.records.put(&key, record);
        phone.find(&digits.parse().unwrap()).await.unwrap();
        taken_from = key;
    }
}

#[tokio::test]
async fn stopping_the_host_ends_its_codes() {
    let site = Site::new().await;
    let (phone, _folder) = site.device("Phone").await;
    let invitation = site.host.invite_with_code(MINUTES).await.unwrap();
    let found = phone
        .find(&invitation.code().unwrap().parse().unwrap())
        .await
        .unwrap();

    timeout(Duration::from_secs(10), site.host.stop())
        .await
        .expect("it doesn't wait for the person");

    assert_eq!(invitation.paired().await, None);
    assert!(!invitation.code_voided().await);
    let refused = found.join().await;
    assert!(refused.is_err(), "{refused:?}");
}

#[test]
fn a_code_reads_however_it_was_typed() {
    let code: ShortCode = "482159320718".parse().unwrap();
    assert_eq!(code.to_string(), "4821 5932 0718");
    for text in ["4821 5932 0718", "4821-5932-0718", " 482 159 320 718\n"] {
        assert_eq!(text.parse(), Ok(code), "{text:?}");
    }
    for text in [
        "",
        "4821 5932 071",
        "4821 5932 07188",
        "4821 5932 071a",
        "link1aaaa",
    ] {
        assert_eq!(text.parse::<ShortCode>(), Err(InvalidCode), "{text:?}");
    }
    assert!(!format!("{code:?}").contains("4821"));
}

#[tokio::test]
async fn a_device_shows_a_code_of_its_host_and_hears_when_it_is_void() {
    let site = Site::new().await;
    let (phone, _phone_folder) = site.device("Phone").await;
    let invitation = site.host.invite(MINUTES).await;
    phone.pair(&read(&invitation)).await.unwrap();
    let (laptop, _laptop_folder) = site.device("Laptop").await;

    let invitation = phone
        .invite_to(site.host.id(), MINUTES, true)
        .await
        .unwrap();
    let code = invitation.code().unwrap().to_owned();
    for by in 1..=3 {
        laptop.find(&off_by(&code, by)).await.unwrap_err();
    }

    let voided = timeout(Duration::from_secs(5), invitation.code_voided()).await;
    assert_eq!(voided, Ok(true));
    // The link still works.
    laptop.pair(&read(&invitation)).await.unwrap();
    let joined = timeout(Duration::from_secs(5), invitation.paired()).await;
    assert_eq!(joined.unwrap().unwrap().id, laptop.id());
}
