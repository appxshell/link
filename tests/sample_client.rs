//! The sample client and a small app of the tests' own, headless, against a real host: `Link` as TSX calls it, over
//! real connections.
//!
//! `nsh test` can't do this, since it gives an app no data folder to keep a key in.

#[path = "../crates/link-core/tests/support/discovery_service.rs"]
mod discovery_service;

use std::{
    fs,
    future::pending,
    net::Ipv4Addr,
    path::Path,
    sync::{Arc, OnceLock},
    time::Duration,
};

use axum::{
    Router,
    body::{Body, Bytes},
    http::{HeaderMap, Method, StatusCode, Uri},
    routing::{any, get, post},
};
use discovery_service::DiscoveryService;
use http_body_util::channel::Channel;
use iroh_relay::server::{RelayConfig, Server, ServerConfig};
use link_core::{
    CodeError, Host, HostConfig, KeyStore,
    iroh::{
        RelayMode, RelayUrl,
        endpoint::{RecvStream, SendStream},
    },
};
use nsh_core::prelude::Registry;
use nsh_engine::{Bundle, EngineConfig};
use nsh_testing::Headless;
use tempfile::TempDir;
use tokio::{runtime::Runtime, time::sleep};

const ECHO: &[u8] = b"xshell/echo/1";

/// An app that puts streams through what the sample client doesn't, and shows what came of it.
const STREAMS: &str = r#"
import { mount, signal, Text } from "nsh";
import { Link } from "xshell-link";

const outcome = signal("");
mount(() => <Text>{outcome()}</Text>);

const bytes = (text: string) => new TextEncoder().encode(text);
const code = (work: Promise<unknown>) => work.then(() => "none", (error) => error.code);

await Link.start({ name: "Phone" });
const host = await Link.pair("LINK");
const seen: string[] = [];

const ordered = await Link.open(host.id, "xshell/echo/1");
for (const part of ["a", "b", "c", "d"]) void ordered.send(bytes(part.repeat(1000)));
void ordered.finish();
let all = "";
for (let more = await ordered.read(); more !== null; more = await ordered.read()) all += new TextDecoder().decode(more);
seen.push(all.replace(/(.)\1*/g, "$1"), String(all.length));
seen.push(String(await ordered.read()), await code(ordered.send(bytes("more"))));

const closed = await Link.open(host.id, "xshell/echo/1");
await closed.send(bytes("never mind"));
const waiting = closed.read();
closed.close();
seen.push(String(await waiting), await code(closed.send(bytes("more"))));

const reset = await Link.open(host.id, "xshell/echo/1");
await reset.send(bytes("reset"));
await reset.finish();
seen.push(await code(reset.read()));

seen.push(await code(Link.open("nobody", "xshell/echo/1")));
outcome.set(seen.join(" "));
"#;

/// Calls what a short code needs of `Link`, and shows what came of it.
const BY_CODE: &str = r#"
import { mount, signal, Text } from "nsh";
import { Link } from "xshell-link";

const outcome = signal("");
mount(() => <Text>{outcome()}</Text>);

const code = (work: Promise<unknown>) => work.then(() => "none", (error) => error.code);

await Link.start({ name: "Phone", discovery: "DISCOVERY" });
const seen = [await code(Link.find("1234")), await code(Link.find("WRONG"))];

const declined = await Link.find("CODE");
seen.push(declined.name);
declined.leave();
seen.push(await code(declined.join()));

const found = await Link.find("CODE");
const joined = await found.join();
seen.push(joined.name);
outcome.set(seen.join(", "));
"#;

/// Sends requests as an app may, and shows what came of each.
const REQUESTS: &str = r#"
import { mount, signal, Text } from "nsh";
import { Link } from "xshell-link";

const outcome = signal("");
mount(() => <Text>{outcome()}</Text>);

const code = (work: Promise<unknown>) => work.then(() => "none", (error) => error.code ?? error.message);

await Link.start({ name: "Phone" });
const { id } = await Link.pair("LINK");
const seen: string[] = [];

const put = await Link.fetch(id, "/echo?a=1", { method: "PUT", headers: { "x-kind": "note" }, body: "hello" });
seen.push(String(put.status), String(put.headers.get("x-head")), await put.text());

const pieces = ["a", "b", "c"].map((piece) => new TextEncoder().encode(piece.repeat(100_000)));
const streamed = await Link.fetch(id, "/echo", { method: "POST", body: ReadableStream.from(pieces), duplex: "half" });
seen.push(String((await streamed.bytes()).length));

const nothing = await Link.fetch(id, "/nothing");
seen.push(String(nothing.status), String(nothing.body));
seen.push(String((await Link.fetch(id, "/other")).status));
const early = await Link.fetch(id, "/early", { method: "POST", body: "a".repeat(4_000_000) });
seen.push(String(early.status), await early.text());

const stopping = new AbortController();
const never = code(Link.fetch(id, "/never", { signal: stopping.signal }));
stopping.abort(new Error("enough"));
seen.push(await never);
const counting = await Link.fetch(id, "/count");
for await (const _ of counting.body!) break;
const failing = new ReadableStream({ pull: (controller) => controller.error(new Error("no source")) });
seen.push(await code(Link.fetch(id, "/echo", { method: "POST", body: failing, duplex: "half" })));

const breaks = await Link.fetch(id, "/breaks");
seen.push(await code(breaks.text()));
seen.push(await code(Link.fetch("nobody", "/")), await code(Link.fetch(id, "other")));
outcome.set(seen.join(" | "));
"#;

const MINUTES: Duration = Duration::from_secs(5 * 60);

fn ui_sets() -> Vec<Registry> {
    vec![nsh_base::registry(), xshell_link::registry()]
}

/// The app, built once for every test.
fn app() -> Bundle {
    static APP: OnceLock<Bundle> = OnceLock::new();
    APP.get_or_init(|| {
        let entry = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/client/App.tsx");
        nsh_testing::compile_tsx(entry, &ui_sets()).expect("the sample client builds")
    })
    .clone()
}

/// The app with another address of the discovery service, as a developer changes it: a copy in `folder`.
fn app_with(discovery: &str, folder: &Path) -> Bundle {
    let repository = Path::new(env!("CARGO_MANIFEST_DIR"));
    let sample = repository.join("examples/client");
    for part in ["src", "locales"] {
        fs::create_dir(folder.join(part)).unwrap();
        for file in fs::read_dir(sample.join(part)).unwrap() {
            let file = file.unwrap();
            fs::copy(file.path(), folder.join(part).join(file.file_name())).unwrap();
        }
    }
    let change = |file: &str, from: &str, to: &str| {
        let text = fs::read_to_string(sample.join(file)).unwrap();
        assert!(text.contains(from), "{file} has no {from}");
        fs::write(folder.join(file), text.replace(from, to)).unwrap();
    };
    let home = repository.to_str().unwrap().replace('\\', "/");
    change("nsh.json", "../..", &home);
    change("nsh.lock", "../..", &home);
    change(
        "src/connection.ts",
        "https://dns.link.xshell.app",
        discovery,
    );
    for file in ["App.tsx", "theme.json"] {
        fs::copy(sample.join(file), folder.join(file)).unwrap();
    }
    nsh_testing::compile_tsx(folder.join("App.tsx"), &ui_sets()).expect("the copy builds")
}

/// Opens the app with its data in `folder`, as the system opens it again and again.
fn open(folder: &Path) -> Headless {
    open_app(app(), folder)
}

fn open_app(app: Bundle, folder: &Path) -> Headless {
    let mut config = EngineConfig::new(app);
    config.ui_sets = ui_sets();
    config.data_dir = Some(folder.to_owned());
    let mut app = Headless::start(config).unwrap();
    app.wait_for("Join a computer").unwrap();
    app
}

/// Opens an app that is `source`, with all of it in `folder`.
fn open_source(source: &str, folder: &Path) -> Headless {
    // As the sample client is set up, for what it depends on.
    let repository = env!("CARGO_MANIFEST_DIR").replace('\\', "/");
    for part in ["nsh.json", "nsh.lock", "theme.json"] {
        let sample = Path::new(&repository).join("examples/client").join(part);
        let text = fs::read_to_string(sample).unwrap();
        fs::write(folder.join(part), text.replace("../..", &repository)).unwrap();
    }
    let entry = folder.join("App.tsx");
    fs::write(&entry, source).unwrap();
    let mut config = EngineConfig::new(nsh_testing::compile_tsx(&entry, &ui_sets()).unwrap());
    config.ui_sets = ui_sets();
    config.data_dir = Some(folder.join("data"));
    Headless::start(config).unwrap()
}

/// A host like the sample host, which answers each message with it and its own name.
struct Computer {
    runtime: Runtime,
    host: Arc<Host>,
    meeting: Option<Meeting>,
    _folder: TempDir,
}

impl Computer {
    fn start() -> Self {
        Self::start_with(Runtime::new().unwrap(), None)
    }

    /// One that can offer short codes.
    fn start_with_codes() -> Self {
        let runtime = Runtime::new().unwrap();
        let meeting = runtime.block_on(Meeting::start());
        Self::start_with(runtime, Some(meeting))
    }

    fn start_with(runtime: Runtime, meeting: Option<Meeting>) -> Self {
        let folder = tempfile::tempdir().unwrap();
        let host = runtime.block_on(run_host(&folder.path().join("link"), meeting.as_ref()));
        Self {
            runtime,
            host,
            meeting,
            _folder: folder,
        }
    }

    fn invite(&self) -> String {
        let invitation = self.runtime.block_on(self.host.invite(MINUTES));
        invitation.link().to_owned()
    }

    /// The digits of a new short code, once the host is on its relay.
    fn code(&self) -> String {
        self.runtime.block_on(async {
            loop {
                match self.host.invite_with_code(MINUTES).await {
                    Ok(invitation) => return invitation.code().unwrap().to_owned(),
                    Err(CodeError::NoRelay) => sleep(Duration::from_millis(50)).await,
                    Err(error) => panic!("no code: {error}"),
                }
            }
        })
    }

    fn discovery(&self) -> &str {
        &self.meeting.as_ref().unwrap().service.address
    }

    fn stop(&self) {
        self.runtime.block_on(self.host.stop());
    }

    fn remove_every_device(&self) {
        for device in self.host.devices() {
            self.runtime.block_on(self.host.revoke(device.id)).unwrap();
        }
    }
}

/// What a host needs to offer short codes: a relay and a discovery service, both on this computer.
struct Meeting {
    service: DiscoveryService,
    relay: RelayUrl,
    _relay: Server,
}

impl Meeting {
    async fn start() -> Self {
        let mut config = ServerConfig::default();
        config.relay = Some(RelayConfig::new((Ipv4Addr::LOCALHOST, 0)));
        let relay = Server::spawn(config).await.unwrap();
        let address = relay.http_addr().unwrap();
        Self {
            service: DiscoveryService::start().await,
            relay: format!("http://{address}").parse().unwrap(),
            _relay: relay,
        }
    }
}

async fn run_host(folder: &Path, meeting: Option<&Meeting>) -> Arc<Host> {
    let relays = meeting.map(|meeting| RelayMode::custom([meeting.relay.clone()]));
    let host = Host::start(HostConfig {
        state_folder: folder.to_owned(),
        key_store: KeyStore::File,
        name: "Home computer".to_owned(),
        relays: relays.unwrap_or(RelayMode::Disabled),
        next_relays: Vec::new(),
        announce_locally: false,
        discovery: meeting.map(|meeting| meeting.service.address.clone()),
        pairing_page: Some("https://link.xshell.app/pair".to_owned()),
        alpns: vec![ECHO.to_vec()],
    })
    .await
    .unwrap();
    let host = Arc::new(host);
    let accepting = Arc::clone(&host);
    host.serve(app_of_the_host());
    tokio::spawn(async move {
        while let Some(arrival) = accepting.accept().await {
            tokio::spawn(async move {
                while let Ok((send, receive)) = arrival.connection.accept_bi().await {
                    tokio::spawn(echo(send, receive));
                }
            });
        }
    });
    host
}

/// What the sample host does, faster, and what the tests ask besides.
fn app_of_the_host() -> Router {
    let echo = async |method: Method, uri: Uri, headers: HeaderMap, body: Bytes| {
        let kind = headers
            .get("x-kind")
            .map_or("-", |kind| kind.to_str().unwrap());
        let head = format!("{method} {uri} {kind}");
        (StatusCode::CREATED, [("x-head", head)], body)
    };
    Router::new()
        .route(
            "/messages",
            post(async |message: String| format!("{message}, from Home computer")),
        )
        .route("/count", get(count))
        .route("/echo", any(echo))
        .route("/nothing", get(async || StatusCode::NO_CONTENT))
        .route("/never", get(async || pending::<()>().await))
        .route("/breaks", get(breaks))
        .route("/early", post(async || (StatusCode::FORBIDDEN, "no")))
}

async fn breaks() -> Body {
    let (mut pieces, body) = Channel::<Bytes, &str>::new(1);
    tokio::spawn(async move {
        pieces.send_data("one".into()).await.unwrap();
        sleep(Duration::from_millis(200)).await;
        pieces.abort("no more");
    });
    Body::new(body)
}

/// Counts, five a second, until the device wants no more.
async fn count() -> Body {
    let (mut numbers, body) = Channel::<Bytes>::new(1);
    tokio::spawn(async move {
        for number in 1.. {
            if numbers
                .send_data(format!("{number}\n").into())
                .await
                .is_err()
            {
                return;
            }
            sleep(Duration::from_millis(200)).await;
        }
    });
    Body::new(body)
}

/// Sends back all that the device sent, once it has ended its side. After `reset` it gives the stream up instead.
async fn echo(mut send: SendStream, mut receive: RecvStream) {
    // An error when the device gives it up.
    let Ok(all) = receive.read_to_end(1024 * 1024).await else {
        return;
    };
    if all == b"reset" {
        return send.reset(1_u32.into()).unwrap();
    }
    send.write_all(&all).await.unwrap();
    send.finish().unwrap();
}

/// Pastes `link` and agrees to join.
fn join(app: &mut Headless, link: &str) {
    app.type_text("label:Pairing link or code", link).unwrap();
    app.press("role:button[Join]").unwrap();
    app.press("id:join-question >> role:button[Join]").unwrap();
}

/// `code` with another last digit.
fn wrong(code: &str) -> String {
    let (start, last) = code.split_at(code.len() - 1);
    format!("{start}{}", if last == "0" { "1" } else { "0" })
}

/// Waits until the question before joining is gone.
fn answered(app: &mut Headless) {
    app.wait_for_gone("id:join-question", Duration::from_secs(30))
        .unwrap();
}

/// Waits until the computer is joined and the question is gone.
fn joined(app: &mut Headless) {
    shows(app, "role:button[Send]");
    answered(app);
}

/// Waits for `text`, longer than NSH's own steps do: this goes over a network.
fn shows(app: &mut Headless, text: &str) {
    app.wait_for_within(text, Duration::from_secs(30)).unwrap();
}

#[test]
fn a_person_joins_by_link_and_is_answered_after_a_restart_too() {
    let computer = Computer::start();
    let data = tempfile::tempdir().unwrap();
    let mut app = open(data.path());

    join(&mut app, &computer.invite());
    joined(&mut app);
    app.press("role:button[Send]").unwrap();
    shows(&mut app, "hello, from Home computer");
    drop(app);

    let mut app = open(data.path());
    joined(&mut app);
    app.press("role:button[Send]").unwrap();
    shows(&mut app, "hello, from Home computer");
}

#[test]
fn a_person_sees_whether_the_computer_is_online_and_how_it_is_reached() {
    let computer = Computer::start();
    let data = tempfile::tempdir().unwrap();
    let mut app = open(data.path());

    join(&mut app, &computer.invite());
    shows(
        &mut app,
        "id:status >> text:/^Online · Direct · [0-9]+ ms$/",
    );

    computer.stop();
    shows(&mut app, "id:status >> text:Offline");
}

#[test]
fn a_person_is_answered_while_the_computer_counts() {
    let computer = Computer::start();
    let data = tempfile::tempdir().unwrap();
    let mut app = open(data.path());
    join(&mut app, &computer.invite());
    joined(&mut app);

    app.press("role:button[Count]").unwrap();
    shows(&mut app, "text:/^[2-9]$/");
    app.press("role:button[Send]").unwrap();
    shows(&mut app, "hello, from Home computer");
    app.press("role:button[Stop counting]").unwrap();
    shows(&mut app, "role:button[Count]");
}

#[test]
fn a_stream_keeps_its_order_and_says_how_it_ended() {
    let computer = Computer::start();
    let folder = tempfile::tempdir().unwrap();
    let mut app = open_source(&STREAMS.replace("LINK", &computer.invite()), folder.path());

    shows(
        &mut app,
        "abcd 4000 null ERR_LINK_ENDED null ERR_LINK_ENDED ERR_LINK_INTERRUPTED ERR_LINK_UNKNOWN_HOST",
    );
}

#[test]
fn an_app_sends_requests_as_with_fetch() {
    let computer = Computer::start();
    let folder = tempfile::tempdir().unwrap();
    let mut app = open_source(&REQUESTS.replace("LINK", &computer.invite()), folder.path());

    shows(
        &mut app,
        "201 | PUT /echo?a=1 note | hello | 300000 | 204 | null | 404 | 403 | no | enough | no source | ERR_LINK_INTERRUPTED | ERR_LINK_UNKNOWN_HOST | a path begins with \"/\": other",
    );
}

#[test]
fn a_person_joins_by_code_once_it_has_shown_whose_it_is() {
    let computer = Computer::start_with_codes();
    let code = computer.code();
    let copy = tempfile::tempdir().unwrap();
    let data = tempfile::tempdir().unwrap();
    let app = app_with(computer.discovery(), copy.path());
    let mut app = open_app(app, data.path());

    app.type_text("label:Pairing link or code", &wrong(&code))
        .unwrap();
    app.press("role:button[Join]").unwrap();
    shows(
        &mut app,
        "The computer shows another code. Check it, or make a new one there if it is the same.",
    );
    app.press("label:Clear").unwrap();
    app.type_text("label:Pairing link or code", &code).unwrap();
    app.press("role:button[Join]").unwrap();
    shows(&mut app, "id:join-question >> text:Join Home computer?");
    assert!(computer.host.devices().is_empty());
    app.press("id:join-question >> role:button[Join]").unwrap();

    joined(&mut app);
    app.press("role:button[Send]").unwrap();
    shows(&mut app, "hello, from Home computer");
}

#[test]
fn an_app_finds_a_host_by_code_and_joins_or_leaves_it() {
    let computer = Computer::start_with_codes();
    let code = computer.code();
    let folder = tempfile::tempdir().unwrap();
    let source = BY_CODE
        .replace("DISCOVERY", computer.discovery())
        .replace("WRONG", &wrong(&code))
        .replace("CODE", &code);
    let mut app = open_source(&source, folder.path());

    shows(
        &mut app,
        "ERR_LINK_INVALID_CODE, ERR_LINK_WRONG_CODE, Home computer, ERR_LINK_ENDED, Home computer",
    );
}

#[test]
fn a_used_link_is_refused_and_joins_nothing() {
    let computer = Computer::start();
    let link = computer.invite();
    let [first, second] = [(); 2].map(|()| tempfile::tempdir().unwrap());
    let mut app = open(first.path());
    join(&mut app, &link);
    joined(&mut app);
    drop(app);

    let mut app = open(second.path());
    join(&mut app, &link);

    shows(
        &mut app,
        "This link has already been used. Make a new one on the computer.",
    );
    assert!(!app.shows("role:button[Try again]"));
    app.press("role:button[Close]").unwrap();
    assert!(app.shows("No computers joined yet"));
}

#[test]
fn a_pairing_that_could_not_be_saved_is_tried_again_with_the_same_link() {
    let [first, second] = [(); 2].map(|()| Computer::start());
    let data = tempfile::tempdir().unwrap();
    let mut app = open(data.path());
    join(&mut app, &first.invite());
    joined(&mut app);
    // A folder where the list of joined hosts goes, so that it can't be written.
    let list = data.path().join("link/hosts.json");
    fs::remove_file(&list).unwrap();
    fs::create_dir(&list).unwrap();

    join(&mut app, &second.invite());
    shows(
        &mut app,
        "This device couldn't save the change. Free some space, then try again.",
    );
    fs::remove_dir(&list).unwrap();
    app.press("role:button[Try again]").unwrap();

    answered(&mut app);
    assert_eq!(app.screen().count("text:Forget"), Ok(2));
}

#[test]
fn a_removed_device_is_told_and_can_forget_the_computer() {
    let computer = Computer::start();
    let data = tempfile::tempdir().unwrap();
    let mut app = open(data.path());
    join(&mut app, &computer.invite());
    joined(&mut app);
    computer.remove_every_device();
    shows(
        &mut app,
        "Removed this device. Join it again with a new link",
    );

    app.press("role:button[Send]").unwrap();
    shows(
        &mut app,
        "The computer has removed this device. Join it again with a new link.",
    );
    app.press("text:Forget").unwrap();
    app.press("id:forget-question >> role:button[Forget]")
        .unwrap();

    shows(&mut app, "No computers joined yet");
}
