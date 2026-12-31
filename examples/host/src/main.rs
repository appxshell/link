//! The sample host: the smallest headless program that embeds xshell-link-sdk. It pairs devices from the terminal it runs in
//! and answers what they send. `examples/host/README.md` says how to run it.

mod invitation;

use std::{
    collections::HashMap,
    io::{self, IsTerminal},
    path::PathBuf,
    process::ExitCode,
    sync::Arc,
    thread,
    time::Duration,
};

use axum::{
    Extension, Router,
    body::{Body, Bytes},
    extract::{DefaultBodyLimit, State},
    routing::{get, post},
};
use clap::Parser;
use http_body_util::channel::Channel;
use tokio::{select, sync::mpsc, time::interval};
use xshell_link_sdk::{
    Device, DevicePresence, Host, HostConfig, KeyStore, Management, StartError,
    iroh::{RelayMode, RelayUrl},
};

/// The longest message it reads, in bytes.
const MAX_MESSAGE: usize = 64 * 1024;

/// A host with no screen: it pairs devices from the terminal and answers their messages.
#[derive(Debug, Parser)]
#[command(name = "sample-host", version)]
struct Options {
    /// The folder for the host's key and its list of paired devices, made if missing. Losing it is losing every pairing
    #[arg(long, value_name = "FOLDER")]
    state_folder: PathBuf,

    /// What devices show this host as
    #[arg(long, default_value = "Sample host")]
    name: String,

    /// A relay that devices elsewhere reach this host through. Give it again for more. Without one, only devices that
    /// can reach this computer directly can connect, usually those on the same network
    #[arg(long, value_name = "URL")]
    relay: Vec<RelayUrl>,

    /// A relay this host will move to. Devices that connect meanwhile remember it, so that they still find the host once
    /// it is started with that relay instead. Give it again for more
    #[arg(long, value_name = "URL")]
    next_relay: Vec<RelayUrl>,

    /// Don't say on the local network where this host is. Paired devices there then find it only while its address is the
    /// one they know, or through a relay
    #[arg(long)]
    unannounced: bool,

    /// The web address of the discovery service, by which a device finds this host with a short code. The device needs the
    /// same one
    #[arg(long, value_name = "URL")]
    discovery: Option<String>,

    /// The page that pairing links lead to. The app must have claimed it for a link to open the app
    #[arg(
        long,
        value_name = "URL",
        default_value = "https://link.xshell.app/pair"
    )]
    pairing_page: String,

    /// Show a pairing link at start even if a device has already paired
    #[arg(long)]
    invite: bool,

    /// Like --invite, and give each link a short code too, for a device where it can be neither scanned nor pasted
    #[arg(long, requires = "discovery", requires = "relay")]
    code: bool,
}

#[tokio::main]
async fn main() -> ExitCode {
    let options = Options::parse();
    let with_code = options.code;
    let invite = options.invite || with_code;
    // Before the host starts, so that no signal ends the program without a goodbye.
    let mut stop = match StopSignal::listen() {
        Ok(stop) => stop,
        Err(error) => return failed(&error),
    };
    let name = options.name.clone();
    let host = match start(options).await {
        Ok(host) => Arc::new(host),
        Err(error) => return failed(&error),
    };

    let devices = host.devices();
    println!("{name} is running. Press Ctrl-C to stop it.");
    for device in &devices {
        println!("Paired with {}", device.name);
    }
    if invite || devices.is_empty() {
        tokio::spawn(invitation::offer(Arc::clone(&host), with_code));
    }
    host.serve(app(name.clone()));
    tokio::spawn(tell_who_is_there(Arc::clone(&host)));
    let mut enter = enter_pressed();
    loop {
        select! {
            Some(()) = enter.recv() => {
                tokio::spawn(invitation::offer(Arc::clone(&host), with_code));
            }
            () = stop.received() => break,
        }
    }
    host.stop().await;
    println!("{name} has stopped.");
    ExitCode::SUCCESS
}

async fn start(options: Options) -> Result<Host, StartError> {
    let relays = if options.relay.is_empty() {
        RelayMode::Disabled
    } else {
        RelayMode::custom(options.relay)
    };
    Host::start(HostConfig {
        state_folder: options.state_folder,
        key_store: KeyStore::File,
        name: options.name,
        relays,
        next_relays: options.next_relay,
        announce_locally: !options.unannounced,
        discovery: options.discovery,
        pairing_page: Some(options.pairing_page),
        management: Management::Everyone,
        alpns: Vec::new(),
    })
    .await
}

fn failed(error: &dyn std::error::Error) -> ExitCode {
    eprintln!("{error}");
    ExitCode::FAILURE
}

/// Says which devices come and go, until the host has stopped.
async fn tell_who_is_there(host: Arc<Host>) {
    let mut there = HashMap::new();
    let mut changes = host.changes();
    loop {
        let mut now = HashMap::new();
        for device in host.devices() {
            if matches!(
                host.presence(device.id),
                Some(DevicePresence::Online { .. })
            ) {
                now.insert(device.id, device.name);
            }
        }
        for (id, name) in &now {
            if !there.contains_key(id) {
                println!("{name} is connected");
            }
        }
        for (id, name) in &there {
            if !now.contains_key(id) {
                println!("{name} is gone");
            }
        }
        there = now;
        if !changes.next().await {
            return;
        }
    }
}

/// What the host does for its devices.
fn app(name: String) -> Router {
    Router::new()
        .route("/messages", post(answer))
        .route("/count", get(count))
        .layer(DefaultBodyLimit::max(MAX_MESSAGE))
        .with_state(name)
}

async fn answer(
    State(name): State<String>,
    Extension(device): Extension<Device>,
    message: String,
) -> String {
    // With escapes: a message comes from outside, and mustn't act on this terminal.
    println!("{}: {message:?}", device.name);
    format!("{message}, from {name}")
}

/// Sends a number a second, a line each, until the device wants no more or is gone.
async fn count(Extension(device): Extension<Device>) -> Body {
    println!("{}: counting", device.name);
    let (mut numbers, body) = Channel::<Bytes>::new(1);
    tokio::spawn(async move {
        let mut second = interval(Duration::from_secs(1));
        let mut number = 0;
        loop {
            second.tick().await;
            let line = format!("{}\n", number + 1);
            if numbers.send_data(line.into()).await.is_err() {
                break;
            }
            number += 1;
        }
        println!("{}: counted to {number}", device.name);
    });
    Body::new(body)
}

/// Hears each press of Enter, when a person is there to press it.
fn enter_pressed() -> mpsc::Receiver<()> {
    let (pressed, enter) = mpsc::channel(1);
    if io::stdin().is_terminal() {
        // A thread of its own: a read from the terminal can't be called off, and would keep the program from ending.
        thread::spawn(move || {
            while io::stdin()
                .read_line(&mut String::new())
                .is_ok_and(|read| read > 0)
            {
                if pressed.blocking_send(()).is_err() {
                    break;
                }
            }
        });
    }
    enter
}

/// Ctrl-C, and on Unix also what systemd and Docker stop a program with.
struct StopSignal {
    #[cfg(unix)]
    interrupt: tokio::signal::unix::Signal,
    #[cfg(unix)]
    terminate: tokio::signal::unix::Signal,
    #[cfg(windows)]
    interrupt: tokio::signal::windows::CtrlC,
}

impl StopSignal {
    #[cfg(unix)]
    fn listen() -> io::Result<Self> {
        use tokio::signal::unix::{SignalKind, signal};
        Ok(Self {
            interrupt: signal(SignalKind::interrupt())?,
            terminate: signal(SignalKind::terminate())?,
        })
    }

    #[cfg(windows)]
    fn listen() -> io::Result<Self> {
        Ok(Self {
            interrupt: tokio::signal::windows::ctrl_c()?,
        })
    }

    async fn received(&mut self) {
        #[cfg(unix)]
        select! {
            _ = self.interrupt.recv() => {}
            _ = self.terminate.recv() => {}
        }
        #[cfg(windows)]
        self.interrupt.recv().await;
    }
}
