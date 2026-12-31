//! The sample client and a small app of the tests' own, headless, against a real host: `Link` as TSX calls it, over
//! real connections.
//!
//! `nsh test` can't do this, since it gives an app no data folder to keep a key in.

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
    http::{HeaderMap, Method, Request, StatusCode, Uri},
    routing::{any, get, post},
};
use http_body_util::{Empty, channel::Channel};
use iroh_relay::server::{RelayConfig, Server, ServerConfig};
use nsh_core::{
    platform::{Idiom, Os},
    prelude::Registry,
};
use nsh_engine::{Bundle, EngineConfig};
use nsh_testing::Headless;
use tempfile::TempDir;
use tokio::{
    runtime::Runtime,
    time::{sleep, timeout},
};
use xshell_link_core::{
    Client, ClientConfig, Host, HostConfig, KeyStore, Management,
    iroh::{
        RelayMode, RelayUrl,
        endpoint::{RecvStream, SendStream},
    },
};

const ECHO: &[u8] = b"xshell/echo/1";

/// An app that puts streams through what the sample client doesn't, and shows what came of it.
const STREAMS: &str = r#"
import { mount, signal, Text } from "nsh";
import { Link } from "xshell-link-nsh";

const outcome = signal("");
mount(() => <Text>{outcome()}</Text>);

const bytes = (text: string) => new TextEncoder().encode(text);
const code = (work: Promise<unknown>) => work.then(() => "none", (error) => error.code);

await Link.start({ name: "Phone" });
const host = await Link.pair("CODE");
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

/// Sends requests as an app may, and shows what came of each.
const REQUESTS: &str = r#"
import { mount, signal, Text } from "nsh";
import { Link } from "xshell-link-nsh";

const outcome = signal("");
mount(() => <Text>{outcome()}</Text>);

const code = (work: Promise<unknown>) => work.then(() => "none", (error) => error.code ?? error.message);

await Link.start({ name: "Phone" });
const { id } = await Link.pair("CODE");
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

/// Plays both roles in one app: a host, and a client that joins it. Shows what came of what an app may do.
const BOTH: &str = r#"
import { mount, signal, Text } from "nsh";
import { Link, LinkHost } from "xshell-link-nsh";

const outcome = signal("");
mount(() => <Text>{outcome()}</Text>);

const seen: string[] = [];
const code = (work: Promise<unknown>) => work.then(() => "none", (error) => error.code ?? error.message);
const until = async (what: () => boolean) => {
  while (!what()) await new Promise((resolve) => setTimeout(resolve, 20));
};
const text = (bytes: Uint8Array | null) => (bytes ? new TextDecoder().decode(bytes) : "null");
const bytes = (all: string) => new TextEncoder().encode(all);

seen.push(await code(LinkHost.createCode()), await code(LinkHost.serve(() => new Response())));
const options = { name: "Computer", announceLocally: false, protocols: ["xshell/echo/1"] };
await LinkHost.start(options);
await Link.start({ name: "Phone" });
const devices = await LinkHost.devices();
const hosts = await Link.hosts();

const shown = await LinkHost.createCode({ minutes: 1 });
seen.push(String(shown.localOnly), String(shown.expires.getTime() > Date.now()), await code(Link.pair("not a code")));
const [paired, joined] = await Promise.all([shown.paired(), Link.pair(shown.text)]);
seen.push(paired!.name, String(paired!.id === (await Link.id())), String(joined.id === (await LinkHost.id())));
const cancelled = await LinkHost.createCode();
cancelled.cancel();
seen.push(String(await cancelled.paired()));
await until(() => devices()[0]?.presence.state === "online" && hosts()[0]?.presence.state === "online");

seen.push(String((await Link.fetch(joined.id, "/")).status));
let stopped = 0;
await LinkHost.serve(async (request, device) => {
  const { pathname } = new URL(request.url);
  if (pathname === "/echo") {
    const head = `${request.method} ${device.name} ${request.headers.get("x-kind")}`;
    return new Response(request.body, { status: 201, headers: { "x-head": head } });
  }
  if (pathname === "/count") {
    let number = 0;
    const pull = (controller: ReadableStreamDefaultController) => controller.enqueue(bytes(`${++number}\n`));
    return new Response(new ReadableStream({ pull, cancel: () => void stopped++ }, { highWaterMark: 0 }));
  }
  if (pathname === "/idle") {
    return new Response(new ReadableStream({ start: (c) => c.enqueue(bytes("one")), cancel: () => void stopped++ }));
  }
  if (pathname === "/never") {
    await new Promise((resolve) => request.signal.addEventListener("abort", resolve));
    stopped++;
  }
  return Response.json({ path: pathname }, { status: 404 });
});
const echo = await Link.fetch(joined.id, "/echo", { method: "POST", headers: { "x-kind": "note" }, body: "a".repeat(200_000) });
seen.push(String(echo.status), String(echo.headers.get("x-head")), String((await echo.text()).length));
const other = await Link.fetch(joined.id, "/other?x=1");
seen.push(String(other.status), JSON.stringify(await other.json()));
const counting = await Link.fetch(joined.id, "/count");
for await (const _ of counting.body!) break;
const idle = (await Link.fetch(joined.id, "/idle")).body!.getReader();
seen.push(text((await idle.read()).value!));
await idle.cancel();
const giving = new AbortController();
const never = code(Link.fetch(joined.id, "/never", { signal: giving.signal }));
setTimeout(() => giving.abort(new Error("enough")), 200);
seen.push(await never);
await until(() => stopped === 3);

const opened = await Link.open(joined.id, "xshell/echo/1");
await opened.send(bytes("ping"));
const arrival = (await LinkHost.accept())!;
seen.push(arrival.protocol, arrival.device.name, text(await arrival.stream.read()));
await arrival.stream.send(bytes("pong"));
seen.push(text(await opened.read()));

await LinkHost.rename(paired!.id, "My phone");
seen.push(devices()[0]!.name, await code(LinkHost.rename("nobody", "x")), await code(LinkHost.rename(paired!.id, " ")));

const waiting = LinkHost.accept();
await LinkHost.stop();
seen.push(String(await waiting), String(devices().length), await code(LinkHost.accept()));
await until(() => hosts()[0]?.presence.state === "offline");
await LinkHost.start(options);
seen.push(String((await LinkHost.id()) === joined.id));
await LinkHost.serve(() => new Response("back"));
await Link.stop();
seen.push(String(hosts().length), await code(Link.id()));
await Link.start({ name: "Phone" });
await until(() => devices()[0]?.presence.state === "online");
seen.push(await (await Link.fetch(joined.id, "/")).text());

seen.push((await LinkHost.revoke(paired!.id)).name, String(devices().length));
seen.push(await code(Link.fetch(joined.id, "/")));
outcome.set(seen.join(" | "));
"#;

/// An app that is client and host at once, and manages itself.
const MANAGING: &str = r#"
import { mount, signal, Text } from "nsh";
import { Link, LinkHost } from "xshell-link-nsh";

const outcome = signal("");
mount(() => <Text>{outcome()}</Text>);

const seen: string[] = [];
const code = (work: Promise<unknown>) => work.then(() => "none", (error) => error.code ?? error.message);

const options = { name: "Computer", announceLocally: false };
await LinkHost.start(options);
await Link.start({ name: "Phone" });
const { id } = await Link.pair((await LinkHost.createCode()).text);
const devices = await LinkHost.devices();
const self = await Link.id();

const [listed, ...others] = await Link.devicesOf(id);
seen.push(listed!.name, String(listed!.id === self), String(listed!.joined instanceof Date), String(others.length));
await Link.renameOn(id, self, "My phone");
seen.push(devices()[0]!.name, await code(Link.renameOn(id, id, "x")), await code(Link.renameOn(id, "nobody", "x")));
seen.push((await Link.revokeOn(id, self)).name, await code(Link.devicesOf(id)));
while (devices().length > 0) await new Promise((resolve) => setTimeout(resolve, 20));

await LinkHost.stop();
await LinkHost.start({ ...options, managedByDevices: false });
await Link.pair((await LinkHost.createCode()).text);
seen.push(await code(Link.devicesOf(id)), await code(Link.revokeOn(id, self)), String(devices().length));
outcome.set(seen.join(" | "));
"#;

const MINUTES: Duration = Duration::from_secs(5 * 60);

fn ui_sets() -> Vec<Registry> {
    vec![
        nsh_base::registry(),
        nsh_camera::registry(),
        nsh_qr_code::registry(),
        xshell_link_nsh::registry(),
    ]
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

/// Opens the app with its data in `folder`, as the system opens it again and again.
fn open(folder: &Path) -> Headless {
    open_as(folder, Os::Ios, Idiom::Phone)
}

/// Opens the app on a computer, where it can be a host too.
fn open_on_computer(folder: &Path) -> Headless {
    open_as(folder, Os::MacOs, Idiom::Desktop)
}

fn open_as(folder: &Path, os: Os, idiom: Idiom) -> Headless {
    let mut config = EngineConfig::new(app());
    config.environment.os = os;
    config.environment.idiom = idiom;
    config.ui_sets = ui_sets();
    config.data_dir = Some(folder.to_owned());
    let mut app = Headless::start(config).unwrap();
    app.wait_for("id:home").unwrap();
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
    _folder: TempDir,
}

impl Computer {
    fn start() -> Self {
        let runtime = Runtime::new().unwrap();
        let folder = tempfile::tempdir().unwrap();
        let host = runtime.block_on(run_host(&folder.path().join("link")));
        Self {
            runtime,
            host,
            _folder: folder,
        }
    }

    /// The text of a new pairing code.
    fn code(&self) -> String {
        let code = self.runtime.block_on(self.host.create_code(MINUTES));
        code.text().to_owned()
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

/// A relay on this computer.
struct Relay {
    address: RelayUrl,
    _server: Server,
}

impl Relay {
    async fn start() -> Self {
        let mut config = ServerConfig::default();
        config.relay = Some(RelayConfig::new((Ipv4Addr::LOCALHOST, 0)));
        let server = Server::spawn(config).await.unwrap();
        let address = server.http_addr().unwrap();
        Self {
            address: format!("http://{address}").parse().unwrap(),
            _server: server,
        }
    }
}

async fn run_host(folder: &Path) -> Arc<Host> {
    let host = Host::start(HostConfig {
        state_folder: folder.to_owned(),
        key_store: KeyStore::File,
        name: "Home computer".to_owned(),
        relays: RelayMode::Disabled,
        next_relays: Vec::new(),
        announce_locally: false,
        management: Management::Everyone,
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

/// Pastes `code` on the first screen and pairs with it.
fn pair(app: &mut Headless, code: &str) {
    if app.shows("My computers") {
        app.press("label:Connect another computer").unwrap();
    }
    shows(app, "role:button[Paste the pairing code]");
    app.press("role:button[Paste the pairing code]").unwrap();
    app.type_text("label:Pairing code", code).unwrap();
    app.press("role:button[Pair]").unwrap();
}

/// Waits until the app shows the page of the computer it has paired with, to send to.
fn paired(app: &mut Headless) {
    shows(app, "role:button[Send]");
}

/// Opens the page of a computer that the app has paired with before.
fn open_computer(app: &mut Headless, name: &str) {
    let row = format!("id:hosts >> text:{name}");
    shows(app, &row);
    app.press(&row).unwrap();
    paired(app);
}

/// Waits for `text`, longer than NSH's own steps do: this goes over a network.
fn shows(app: &mut Headless, text: &str) {
    app.wait_for_within(text, Duration::from_secs(30)).unwrap();
}

#[test]
fn a_person_pairs_and_is_answered_after_a_restart_too() {
    let computer = Computer::start();
    let data = tempfile::tempdir().unwrap();
    let mut app = open(data.path());

    pair(&mut app, &computer.code());
    paired(&mut app);
    app.press("role:button[Send]").unwrap();
    shows(&mut app, "hello, from Home computer");
    drop(app);

    let mut app = open(data.path());
    open_computer(&mut app, "Home computer");
    app.press("role:button[Send]").unwrap();
    shows(&mut app, "hello, from Home computer");
}

#[test]
fn a_person_sees_whether_the_computer_is_online_and_how_it_is_reached() {
    let computer = Computer::start();
    let data = tempfile::tempdir().unwrap();
    let mut app = open(data.path());

    pair(&mut app, &computer.code());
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
    pair(&mut app, &computer.code());
    paired(&mut app);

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
    let mut app = open_source(&STREAMS.replace("CODE", &computer.code()), folder.path());

    shows(
        &mut app,
        "abcd 4000 null ERR_LINK_ENDED null ERR_LINK_ENDED ERR_LINK_INTERRUPTED ERR_LINK_UNKNOWN_HOST",
    );
}

#[test]
fn an_app_sends_requests_as_with_fetch() {
    let computer = Computer::start();
    let folder = tempfile::tempdir().unwrap();
    let mut app = open_source(&REQUESTS.replace("CODE", &computer.code()), folder.path());

    shows(
        &mut app,
        "201 | PUT /echo?a=1 note | hello | 300000 | 204 | null | 404 | 403 | no | enough | no source | ERR_LINK_INTERRUPTED | ERR_LINK_UNKNOWN_HOST | a path begins with \"/\": other",
    );
}

#[test]
fn an_app_plays_host_from_start_to_stop_and_again() {
    let folder = tempfile::tempdir().unwrap();
    let mut app = open_source(BOTH, folder.path());

    let expected = [
        "ERR_LINK_NOT_STARTED | ERR_LINK_NOT_STARTED | true | true | ERR_LINK_INVALID_CODE",
        "Phone | true | true | null | 503",
        "201 | POST Phone note | 200000 | 404 | {\"path\":\"/other\"} | one | enough",
        "xshell/echo/1 | Phone | ping | pong",
        "My phone | ERR_LINK_UNKNOWN_DEVICE | ERR_LINK_INVALID_NAME",
        "null | 0 | ERR_LINK_NOT_STARTED | true | 0 | ERR_LINK_NOT_STARTED | back",
        "My phone | 0 | ERR_LINK_NOT_PAIRED",
    ];
    shows(&mut app, &expected.join(" | "));
}

#[test]
fn two_people_connect_their_computers_with_the_sample_client_alone() {
    let [computer, laptop] = [(); 2].map(|()| tempfile::tempdir().unwrap());
    let mut host = open_on_computer(computer.path());
    host.press("label:Let devices connect to this computer")
        .unwrap();
    shows(&mut host, "No devices paired yet");
    host.press("role:button[Show a pairing code]").unwrap();
    let code = shown_code(&mut host);

    let mut client = open_on_computer(laptop.path());
    pair(&mut client, &code);
    paired(&mut client);
    shows(&mut client, "id:status >> text:/^Online/");
    shows(&mut host, "id:devices >> text:/^Online/");
    shows(&mut host, "role:button[Show a pairing code]");
    client.press("role:button[Send]").unwrap();
    shows(&mut client, "hello, from Sample client on macOS");
    client.press("role:button[Count]").unwrap();
    shows(&mut client, "text:2");

    drop(client);
    shows(&mut host, "id:devices >> text:Offline");
    let mut client = open_on_computer(laptop.path());
    open_computer(&mut client, "Sample client on macOS");
    shows(&mut client, "id:status >> text:/^Online/");
    shows(&mut host, "id:devices >> text:/^Online/");

    host.press("text:Remove").unwrap();
    host.press("id:remove-question >> role:button[Remove]")
        .unwrap();
    shows(&mut host, "No devices paired yet");
    shows(&mut client, "Removed this device");
    host.press("label:Let devices connect to this computer")
        .unwrap();
    host.wait_for_gone("id:devices", Duration::from_secs(30))
        .unwrap();
}

#[test]
fn a_person_chooses_the_relay_of_their_computer() {
    let runtime = Runtime::new().unwrap();
    let relay = runtime.block_on(Relay::start());
    let relay = relay.address.as_str();
    let folder = tempfile::tempdir().unwrap();
    for entered in [relay, ""] {
        // The second time it is there already.
        let mut host = open_on_computer(folder.path());
        if !entered.is_empty() {
            host.press("id:relay-trigger").unwrap();
            host.type_text("label:Address of the relay", entered)
                .unwrap();
        }
        host.press("label:Let devices connect to this computer")
            .unwrap();
        shows(&mut host, "role:button[Show a pairing code]");
        host.press("role:button[Show a pairing code]").unwrap();
        let code = shown_code(&mut host);

        let (_device, known) = runtime.block_on(device("Phone", &code));
        assert!(known_addresses(&known).contains(relay));
        host.press("label:Let devices connect to this computer")
            .unwrap();
        host.wait_for_gone("id:devices", Duration::from_secs(30))
            .unwrap();
    }
}

/// An app whose host will move to another relay.
const MOVING: &str = r#"
import { mount, signal, Text } from "nsh";
import { LinkHost } from "xshell-link-nsh";

const code = signal("");
mount(() => <Text>{code()}</Text>);

await LinkHost.start({ name: "Computer", announceLocally: false, nextRelays: ["https://next.example.com"] });
code.set(`code ${(await LinkHost.createCode()).text}`);
"#;

#[test]
fn devices_learn_the_relay_that_an_app_will_move_to() {
    let folder = tempfile::tempdir().unwrap();
    let mut app = open_source(MOVING, folder.path());
    shows(&mut app, "text:/^code /");
    let code = app.screen().texts().join(" ").replace("code ", "");

    Runtime::new().unwrap().block_on(async {
        let (_device, known) = device("Phone", &code).await;
        timeout(Duration::from_secs(30), async {
            while !known_addresses(&known).contains("https://next.example.com/") {
                sleep(Duration::from_millis(50)).await;
            }
        })
        .await
        .expect("the device never hears of it");
    });
}

/// Where a device's file says that its hosts are.
fn known_addresses(folder: &TempDir) -> String {
    fs::read_to_string(folder.path().join("link/hosts.json")).unwrap()
}

/// An app that leaves one request's body unread, and shows a pairing code for each of two devices.
const BUSY: &str = r#"
import { mount, signal, Text } from "nsh";
import { LinkHost } from "xshell-link-nsh";

const codes = signal("");
mount(() => <Text>{codes()}</Text>);

await LinkHost.start({ name: "Computer", announceLocally: false, protocols: ["xshell/echo/1"] });
await LinkHost.serve((request, device) =>
  new URL(request.url).pathname === "/unread" ? new Promise<Response>(() => {}) : new Response(device.name));
const both = [await LinkHost.createCode(), await LinkHost.createCode()];
codes.set(["codes", ...both.map(({ text }) => text)].join(" "));
"#;

#[test]
fn a_device_that_sends_faster_than_the_app_reads_holds_up_no_other() {
    let folder = tempfile::tempdir().unwrap();
    let mut app = open_source(BUSY, folder.path());
    shows(&mut app, "text:/^codes /");
    let codes = app.screen().texts().join(" ");
    let [fast, other] = [1, 2].map(|at| codes.split(' ').nth(at).unwrap().to_owned());

    Runtime::new().unwrap().block_on(async {
        let (fast, _fast_folder) = device("Fast", &fast).await;
        let (other, _other_folder) = device("Other", &other).await;
        let host = other.hosts()[0].id;
        let (mut pieces, body) = Channel::<Bytes>::new(1);
        let request = Request::post("/unread").body(body).unwrap();
        let sending = tokio::spawn(async move { fast.fetch(host, request).await.map(drop) });
        // Until nothing more goes out: what the app doesn't read stays with the device.
        let piece = Bytes::from(vec![0; 64 * 1024]);
        let mut sent = 0;
        while let Ok(Ok(())) =
            timeout(Duration::from_secs(1), pieces.send_data(piece.clone())).await
        {
            sent += piece.len();
            assert!(sent < 64 * 1024 * 1024, "the device isn't held back");
        }
        assert!(!sending.is_finished());

        let request = Request::get("/name").body(Empty::<Bytes>::new()).unwrap();
        let answer = timeout(Duration::from_secs(10), other.fetch(host, request));
        let answer = answer.await.expect("the other waits").unwrap();
        assert_eq!(answer.into_body().bytes().await.unwrap(), "Other");
        sending.abort();
    });
}

/// A device that has paired by `code`, and its folder.
async fn device(name: &str, code: &str) -> (Client, TempDir) {
    let folder = tempfile::tempdir().unwrap();
    let client = Client::start(ClientConfig {
        state_folder: folder.path().join("link"),
        key_store: KeyStore::File,
        name: name.to_owned(),
        relays: RelayMode::Disabled,
    })
    .await
    .unwrap();
    client.pair(code).await.unwrap();
    (client, folder)
}

#[test]
fn an_app_manages_a_host_that_lets_it() {
    let folder = tempfile::tempdir().unwrap();
    let mut app = open_source(MANAGING, folder.path());

    let expected = [
        "Phone | true | true | 0",
        "My phone | ERR_LINK_UNKNOWN_DEVICE | ERR_LINK_UNKNOWN_DEVICE",
        "My phone | ERR_LINK_NOT_PAIRED",
        "ERR_LINK_NOT_ALLOWED | ERR_LINK_NOT_ALLOWED | 1",
    ];
    shows(&mut app, &expected.join(" | "));
}

#[test]
fn a_person_manages_the_computer_from_another_device() {
    let computer = Computer::start();
    let [first, second] = [(); 2].map(|()| tempfile::tempdir().unwrap());
    let mut phone = open(first.path());
    pair(&mut phone, &computer.code());
    paired(&mut phone);
    shows(&mut phone, "id:status >> text:/^Online/");

    shows(
        &mut phone,
        "id:host-devices >> text:/^This device · Online/",
    );
    let mut tablet = open(second.path());
    pair(&mut tablet, &computer.code());
    paired(&mut tablet);
    phone.press("role:button[Refresh]").unwrap();
    shows(&mut phone, "id:host-devices >> text:Remove >> nth=1");
    assert_eq!(computer.host.devices().len(), 2);

    phone
        .press("id:host-devices >> text:Remove >> nth=1")
        .unwrap();
    phone
        .press("id:remove-question >> role:button[Remove]")
        .unwrap();
    shows(&mut tablet, "Removed this device");
    phone
        .wait_for_gone(
            "id:host-devices >> text:Remove >> nth=1",
            Duration::from_secs(30),
        )
        .unwrap();
    assert_eq!(computer.host.devices().len(), 1);
}

/// The pairing code that the app shows.
fn shown_code(app: &mut Headless) -> String {
    shows(app, "id:pairing-code");
    let texts = app.screen().texts();
    let code = texts.into_iter().find(|text| text.starts_with("link1"));
    code.unwrap().to_owned()
}

#[test]
fn a_used_code_is_refused_and_pairs_nothing() {
    let computer = Computer::start();
    let code = computer.code();
    let [first, second] = [(); 2].map(|()| tempfile::tempdir().unwrap());
    let mut app = open(first.path());
    pair(&mut app, &code);
    paired(&mut app);
    drop(app);

    let mut app = open(second.path());
    pair(&mut app, &code);

    shows(
        &mut app,
        "This code has already been used. Make a new one on the computer.",
    );
    assert!(app.shows("Connect your computer"));
}

#[test]
fn a_pairing_that_could_not_be_saved_is_tried_again_with_the_same_code() {
    let [first, second] = [(); 2].map(|()| Computer::start());
    let data = tempfile::tempdir().unwrap();
    let mut app = open(data.path());
    pair(&mut app, &first.code());
    paired(&mut app);
    app.back().unwrap();
    // A folder where the list of joined hosts goes, so that it can't be written.
    let list = data.path().join("link/hosts.json");
    fs::remove_file(&list).unwrap();
    fs::create_dir(&list).unwrap();

    pair(&mut app, &second.code());
    shows(
        &mut app,
        "This device couldn't save the change. Free some space, then try again.",
    );
    fs::remove_dir(&list).unwrap();
    app.press("role:button[Pair]").unwrap();

    paired(&mut app);
    app.back().unwrap();
    shows(&mut app, "id:hosts >> text:Home computer >> nth=1");
}

#[test]
fn a_removed_device_is_told_and_can_forget_the_computer() {
    let computer = Computer::start();
    let data = tempfile::tempdir().unwrap();
    let mut app = open(data.path());
    pair(&mut app, &computer.code());
    paired(&mut app);
    computer.remove_every_device();
    shows(&mut app, "id:status >> text:Removed this device");
    app.back().unwrap();
    shows(&mut app, "Removed this device. Pair again with a new code");
    open_computer(&mut app, "Home computer");

    app.press("role:button[Send]").unwrap();
    shows(
        &mut app,
        "The computer has removed this device. Pair again with a new code.",
    );
    app.press("role:button[Remove this computer]").unwrap();
    app.press("id:forget-question >> role:button[Remove]")
        .unwrap();

    shows(&mut app, "Connect your computer");
}
