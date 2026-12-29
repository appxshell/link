//! The sample client and a small app of the tests' own, headless, against a real host: `Link` as TSX calls it, over
//! real connections.
//!
//! `nsh test` can't do this, since it gives an app no data folder to keep a key in.

use std::{
    fs,
    path::Path,
    pin::pin,
    sync::{Arc, OnceLock},
    time::Duration,
};

use link_core::{
    Host, HostConfig, KeyStore,
    iroh::{
        RelayMode,
        endpoint::{RecvStream, SendStream},
    },
};
use nsh_core::prelude::Registry;
use nsh_engine::{Bundle, EngineConfig};
use nsh_testing::Headless;
use tempfile::TempDir;
use tokio::{runtime::Runtime, time::timeout};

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

/// Opens the app with its data in `folder`, as the system opens it again and again.
fn open(folder: &Path) -> Headless {
    let mut config = EngineConfig::new(app());
    config.ui_sets = ui_sets();
    config.data_dir = Some(folder.to_owned());
    let mut app = Headless::start(config).unwrap();
    app.wait_for("Join a computer").unwrap();
    app
}

/// A host like the sample host, which answers each message with it and its own name.
struct Computer {
    runtime: Runtime,
    host: Arc<Host>,
    _folder: TempDir,
}

impl Computer {
    fn start() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let runtime = Runtime::new().unwrap();
        let host = runtime.block_on(run_host(&folder.path().join("link")));
        Self {
            runtime,
            host,
            _folder: folder,
        }
    }

    fn invite(&self) -> String {
        let invitation = self.runtime.block_on(self.host.invite(MINUTES));
        invitation.link().to_owned()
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

async fn run_host(folder: &Path) -> Arc<Host> {
    let host = Host::start(HostConfig {
        state_folder: folder.to_owned(),
        key_store: KeyStore::File,
        name: "Home computer".to_owned(),
        relays: RelayMode::Disabled,
        next_relays: Vec::new(),
        announce_locally: false,
        discovery: None,
        pairing_page: Some("https://link.xshell.app/pair".to_owned()),
        alpns: vec![b"xshell/sample/1".to_vec(), ECHO.to_vec()],
    })
    .await
    .unwrap();
    let host = Arc::new(host);
    let accepting = Arc::clone(&host);
    tokio::spawn(async move {
        while let Some(arrival) = accepting.accept().await {
            tokio::spawn(async move {
                while let Ok((mut send, mut receive)) = arrival.connection.accept_bi().await {
                    if arrival.connection.alpn() == ECHO {
                        tokio::spawn(echo(send, receive));
                        continue;
                    }
                    // The device's own end is not waited for: a count has none for now.
                    let message = receive.read_chunk(1024).await.unwrap().unwrap();
                    if message == b"count\n"[..] {
                        tokio::spawn(count(send, receive));
                        continue;
                    }
                    let message = String::from_utf8(message.to_vec()).unwrap();
                    let answer = format!("{message}, from Home computer");
                    send.write_all(answer.as_bytes()).await.unwrap();
                    send.finish().unwrap();
                }
            });
        }
    });
    host
}

/// Counts, five a second, until the device ends its side.
async fn count(mut send: SendStream, mut receive: RecvStream) {
    let mut ended = pin!(receive.read_to_end(0));
    for number in 1.. {
        send.write_all(format!("{number}\n").as_bytes())
            .await
            .unwrap();
        if let Ok(end) = timeout(Duration::from_millis(200), &mut ended).await {
            end.expect("the device ends its side in order");
            return send.finish().unwrap();
        }
    }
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
    app.type_text("label:Pairing link", link).unwrap();
    app.press("role:button[Join]").unwrap();
    app.press("id:join-question >> role:button[Join]").unwrap();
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
    let entry = folder.path().join("App.tsx");
    fs::write(&entry, STREAMS.replace("LINK", &computer.invite())).unwrap();
    let mut config = EngineConfig::new(nsh_testing::compile_tsx(&entry, &ui_sets()).unwrap());
    config.ui_sets = ui_sets();
    config.data_dir = Some(folder.path().join("data"));
    let mut app = Headless::start(config).unwrap();

    shows(
        &mut app,
        "abcd 4000 null ERR_LINK_ENDED null ERR_LINK_ENDED ERR_LINK_INTERRUPTED ERR_LINK_UNKNOWN_HOST",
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
