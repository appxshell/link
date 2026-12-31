//! The sample host as a person at its terminal and their other device meet it: a process of its own, and a client.

#[path = "../../../crates/link-core/tests/support/discovery_service.rs"]
mod discovery_service;

use std::{net::Ipv4Addr, path::Path, process::Stdio, time::Duration};

use discovery_service::DiscoveryService;
use iroh_relay::server::{RelayConfig, Server, ServerConfig};
use tempfile::TempDir;
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, BufReader, Lines},
    process::{Child, ChildStdout, Command},
    time::timeout,
};
use xshell_link_sdk::{
    Client, ClientConfig, FindError, KeyStore, PairError, PairingLink, ShortCode,
    iroh::{EndpointId, RelayMode, RelayUrl, endpoint::Connection},
};

const SAMPLE: &[u8] = b"xshell/sample/1";

/// Long enough for anything here on a busy computer.
const PATIENCE: Duration = Duration::from_secs(30);

/// A running sample host, and what it prints.
struct SampleHost {
    process: Child,
    lines: Lines<BufReader<ChildStdout>>,
}

impl SampleHost {
    fn start(folder: &Path, relay: Option<&RelayUrl>, more: &[&str]) -> Self {
        let mut command = Command::new(env!("CARGO_BIN_EXE_sample-host"));
        command
            .arg("--state-folder")
            .arg(folder)
            .args(["--name", "Home computer"])
            .args(more);
        if let Some(relay) = relay {
            command.args(["--relay", relay.as_str()]);
        }
        let mut process = command
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .unwrap();
        let lines = BufReader::new(process.stdout.take().unwrap()).lines();
        Self { process, lines }
    }

    /// Reads on to the first line that `wanted` accepts, and returns all lines up to it.
    async fn until(&mut self, wanted: impl Fn(&str) -> bool) -> Vec<String> {
        let mut read = Vec::new();
        let all = async {
            while let Some(line) = self.lines.next_line().await.unwrap() {
                let found = wanted(&line);
                read.push(line);
                if found {
                    return true;
                }
            }
            false
        };
        let found = timeout(PATIENCE, all).await;
        assert!(matches!(found, Ok(true)), "{found:?} after {read:#?}");
        read
    }

    async fn says(&mut self, line: &str) {
        self.until(|printed| printed == line).await;
    }

    /// The link it shows, with the lines above it.
    async fn invitation(&mut self) -> (String, Vec<String>) {
        let mut shown = self.until(|line| line.starts_with("https://")).await;
        (shown.pop().unwrap(), shown)
    }
}

async fn client(folder: &TempDir, relays: RelayMode) -> Client {
    client_with(folder, relays, None).await
}

async fn client_with(folder: &TempDir, relays: RelayMode, discovery: Option<String>) -> Client {
    Client::start(ClientConfig {
        state_folder: folder.path().join("link"),
        key_store: KeyStore::File,
        name: "Aning's phone".to_owned(),
        relays,
        discovery,
    })
    .await
    .unwrap()
}

/// Connects, sends `message` and returns the answer with the connection.
async fn send(client: &Client, host: EndpointId, message: &str) -> (Connection, String) {
    let connection = client.connect(host, SAMPLE).await.unwrap();
    let (mut send, mut receive) = connection.open_bi().await.unwrap();
    send.write_all(message.as_bytes()).await.unwrap();
    send.finish().unwrap();
    let answer = receive.read_to_end(1024).await.unwrap();
    (connection, String::from_utf8(answer).unwrap())
}

/// What a camera reads from the code among `lines`: characters of two modules, black on white.
fn scan(lines: &[String]) -> String {
    let rows: Vec<Vec<char>> = lines
        .iter()
        .filter_map(|line| line.strip_prefix("\x1b[30;107m")?.strip_suffix("\x1b[0m"))
        .map(|row| row.chars().collect())
        .collect();
    assert!(!rows.is_empty(), "no code in {lines:#?}");
    let side = rows[0].len();
    assert!(side <= 80, "wider than a terminal: {side}");
    // Each module as a few pixels, so that the reader has something to find.
    const PIXELS: usize = 4;
    let dark = |x: usize, y: usize| match rows[y / 2][x] {
        '█' => true,
        '▀' => y.is_multiple_of(2),
        '▄' => !y.is_multiple_of(2),
        _ => false,
    };
    let (width, height) = (side * PIXELS, rows.len() * 2 * PIXELS);
    let mut picture = rqrr::PreparedImage::prepare_from_greyscale(width, height, |x, y| {
        if dark(x / PIXELS, y / PIXELS) { 0 } else { 255 }
    });
    let codes = picture.detect_grids();
    assert_eq!(codes.len(), 1, "one code");
    codes[0].decode().unwrap().1
}

async fn relay() -> (Server, RelayUrl) {
    let mut config = ServerConfig::default();
    config.relay = Some(RelayConfig::new((Ipv4Addr::LOCALHOST, 0)));
    let server = Server::spawn(config).await.unwrap();
    let url = format!("http://{}", server.http_addr().unwrap());
    (server, url.parse().unwrap())
}

#[tokio::test]
async fn a_device_scans_the_code_pairs_and_is_answered() {
    let (host_folder, phone_folder) = (TempDir::new().unwrap(), TempDir::new().unwrap());
    let mut host = SampleHost::start(&host_folder.path().join("link"), None, &[]);
    let (link, shown) = host.invitation().await;
    assert!(link.starts_with("https://link.xshell.app/pair#link1"));
    assert_eq!(scan(&shown), link);
    host.until(|line| line.starts_with("No relay is connected"))
        .await;

    let phone = client(&phone_folder, RelayMode::Disabled).await;
    let link: PairingLink = link.parse().unwrap();
    let joined = phone.pair(&link).await.unwrap();
    assert_eq!(joined.name, "Home computer");
    host.says("Aning's phone has paired").await;

    let (connection, answer) = send(&phone, joined.id, "hello\u{1b}[2J").await;
    assert_eq!(answer, "hello\u{1b}[2J, from Home computer");
    host.says("Aning's phone is connected").await;
    host.says(r#"Aning's phone: "hello\u{1b}[2J""#).await;
    connection.close(0u32.into(), b"");
    host.says("Aning's phone is gone").await;

    let other_folder = TempDir::new().unwrap();
    let other = client(&other_folder, RelayMode::Disabled).await;
    let refused = other.pair(&link).await;
    assert!(matches!(refused, Err(PairError::Used)), "{refused:?}");
}

#[tokio::test]
async fn a_person_types_the_code_that_the_terminal_shows() {
    let service = DiscoveryService::start().await;
    let (_relay, url) = relay().await;
    let (host_folder, phone_folder) = (TempDir::new().unwrap(), TempDir::new().unwrap());
    let more = ["--discovery", &service.address, "--code"];
    let state = host_folder.path().join("link");
    let mut host = SampleHost::start(&state, Some(&url), &more);
    let phone = client_with(
        &phone_folder,
        RelayMode::custom([]),
        Some(service.address.clone()),
    )
    .await;
    let before = "Or type this code in the app: ";

    let shown = host.until(|line| line.starts_with(before)).await;
    let code: ShortCode = shown.last().unwrap()[before.len()..].parse().unwrap();
    let found = phone.find(&code).await.unwrap();
    assert_eq!(found.name(), "Home computer");
    for by in 1..=3 {
        let digits = code.to_string().replace(' ', "");
        let (place, secret) = digits.split_at(4);
        let secret = (secret.parse::<u32>().unwrap() + by) % 100_000_000;
        let refused = phone
            .find(&format!("{place}{secret:08}").parse().unwrap())
            .await;
        assert!(
            matches!(refused, Err(FindError::Wrong | FindError::Void)),
            "{refused:?}"
        );
    }
    host.until(|line| line.starts_with("The code was tried too often"))
        .await;

    // Whoever had proved the right one before still joins.
    found.join().await.unwrap();
    host.says("Aning's phone has paired").await;
}

#[tokio::test]
async fn a_request_is_answered_while_the_host_counts() {
    let (host_folder, phone_folder) = (TempDir::new().unwrap(), TempDir::new().unwrap());
    let mut host = SampleHost::start(&host_folder.path().join("link"), None, &[]);
    let (link, _) = host.invitation().await;
    let phone = client(&phone_folder, RelayMode::Disabled).await;
    let joined = phone.pair(&link.parse().unwrap()).await.unwrap();

    let (mut send, receive) = phone.open(joined.id, SAMPLE).await.unwrap();
    send.write_all(b"count\n").await.unwrap();
    let mut lines = BufReader::new(receive).lines();
    assert_eq!(lines.next_line().await.unwrap().unwrap(), "1");
    assert_eq!(lines.next_line().await.unwrap().unwrap(), "2");
    let answer = phone.request(joined.id, SAMPLE, b"hello").await.unwrap();
    assert_eq!(answer, b"hello, from Home computer");
    let early = timeout(Duration::from_millis(1), lines.next_line()).await;
    assert!(early.is_err(), "the answer comes before the next number");
    assert_eq!(lines.next_line().await.unwrap().unwrap(), "3");

    send.finish().unwrap();
    while lines.next_line().await.unwrap().is_some() {}
    host.until(|line| line.starts_with("Aning's phone: counted to "))
        .await;
}

#[tokio::test]
async fn a_paired_device_finds_the_host_after_it_was_replaced() {
    let (_relay, url) = relay().await;
    let (host_folder, phone_folder) = (TempDir::new().unwrap(), TempDir::new().unwrap());
    let state = host_folder.path().join("link");
    let mut host = SampleHost::start(&state, Some(&url), &[]);
    let (link, _) = host.invitation().await;
    let phone = client(&phone_folder, RelayMode::custom([url.clone()])).await;
    let joined = phone.pair(&link.parse().unwrap()).await.unwrap();
    host.says("Aning's phone has paired").await;
    // Not even asked to stop, as when a computer loses power.
    host.process.kill().await.unwrap();

    let mut host = SampleHost::start(&state, Some(&url), &[]);
    host.says("Paired with Aning's phone").await;

    // It needs a moment to reach the relay, and until then can't be found.
    let answered = timeout(PATIENCE, async {
        loop {
            if let Ok(answered) = timeout(
                Duration::from_secs(5),
                send(&phone, joined.id, "still here"),
            )
            .await
            {
                break answered.1;
            }
        }
    });
    assert_eq!(answered.await.unwrap(), "still here, from Home computer");
    // It has a device already, so it showed no new link.
    host.says("Aning's phone is connected").await;
}

#[tokio::test]
async fn a_host_with_a_device_shows_a_link_when_asked() {
    let (host_folder, phone_folder) = (TempDir::new().unwrap(), TempDir::new().unwrap());
    let state = host_folder.path().join("link");
    let mut host = SampleHost::start(&state, None, &[]);
    let (link, _) = host.invitation().await;
    let phone = client(&phone_folder, RelayMode::Disabled).await;
    phone.pair(&link.parse().unwrap()).await.unwrap();
    host.process.kill().await.unwrap();

    let page = "https://my-app.example/join";
    let mut host = SampleHost::start(&state, None, &["--invite", "--pairing-page", page]);

    let (another, _) = host.invitation().await;
    assert!(another.starts_with("https://my-app.example/join#link1"));
    assert_ne!(another, link);
}

#[cfg(unix)]
#[tokio::test]
async fn a_host_told_to_stop_says_goodbye() {
    let (host_folder, phone_folder) = (TempDir::new().unwrap(), TempDir::new().unwrap());
    let mut host = SampleHost::start(&host_folder.path().join("link"), None, &[]);
    let (link, _) = host.invitation().await;
    let phone = client(&phone_folder, RelayMode::Disabled).await;
    let joined = phone.pair(&link.parse().unwrap()).await.unwrap();
    let (connection, _) = send(&phone, joined.id, "hello").await;
    let mut changes = phone.changes();
    let online = async {
        while !matches!(
            phone.presence(joined.id),
            Some(xshell_link_sdk::Presence::Online { .. })
        ) {
            changes.next().await;
        }
    };
    timeout(PATIENCE, online).await.unwrap();

    // What Docker and systemd send.
    let told = std::process::Command::new("kill")
        .arg(host.process.id().unwrap().to_string())
        .status()
        .unwrap();
    assert!(told.success());

    let offline = async {
        connection.closed().await;
        while phone.presence(joined.id) != Some(xshell_link_sdk::Presence::Offline) {
            changes.next().await;
        }
    };
    timeout(Duration::from_secs(5), offline)
        .await
        .expect("the device hears it at once");
    host.says("Home computer has stopped.").await;
    let ended = timeout(PATIENCE, host.process.wait()).await;
    assert!(ended.unwrap().unwrap().success());
}

#[tokio::test]
async fn a_host_that_cannot_start_says_why() {
    let folder = TempDir::new().unwrap();
    let mut process = Command::new(env!("CARGO_BIN_EXE_sample-host"))
        .arg("--state-folder")
        .arg(folder.path().join("link"))
        .args(["--name", "two\nlines"])
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();

    let ended = timeout(PATIENCE, process.wait()).await.unwrap().unwrap();

    assert_eq!(ended.code(), Some(1));
    let mut said = String::new();
    let mut errors = process.stderr.take().unwrap();
    errors.read_to_string(&mut said).await.unwrap();
    assert_eq!(
        said,
        "The name must have 1 to 64 characters, none of them a control character\n"
    );
}
