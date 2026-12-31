//! `Link`, as TSX sees it: starting as a client, pairing by link and by short code, joined hosts with their presence,
//! requests and streams.
//!
//! link-core does the work on the runtime's threads. What is here turns TSX's values into its own and back, and keeps the
//! app's one client.

mod failure;
mod found_host;
mod stream;

use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::SystemTime,
};

use link_core::{
    Changes, Client, ClientConfig, InvalidCode, InvalidLink, KeyStore, PairingLink, ShortCode,
    iroh::{EndpointId, RelayMode, RelayUrl},
};
use nsh_core::prelude::*;
use tokio::sync::OnceCell;

use self::failure::{failed, not_started, start_failed, unknown_host};
pub use self::{found_host::FoundHost, stream::LinkStream};

/// The folder in the app's data folder that is link's.
const STATE_FOLDER: &str = "link";

/// Connects this app to a person's other devices, as a client of their hosts.
#[module]
pub struct Link;

/// How `Link.start` starts this device.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct ClientOptions {
    /// What hosts show this device as, such as "Aning's phone": 1 to 64 characters, none a control character.
    pub name: String,
    /// Relays of the app's own for this device to be reached at (default: none). It reaches a host through the host's.
    pub relays: Option<Vec<String>>,
    /// The web address of the discovery service, by which `Link.find` looks for a host with a short code (default: none).
    /// It has to be the host's.
    pub discovery: Option<String>,
}

/// The way data travels to a host.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum)]
#[prop(rename = "HostPath")]
pub enum Path {
    /// From one device to the other.
    Direct,
    /// Through a relay.
    Relayed,
}

impl From<link_core::Path> for Path {
    fn from(path: link_core::Path) -> Self {
        match path {
            link_core::Path::Direct => Self::Direct,
            link_core::Path::Relayed => Self::Relayed,
        }
    }
}

/// Whether a host can be reached now. `connecting`: this device has just begun to look for it. `offline`: it can't be
/// reached, and this device goes on looking. `notPaired`: it doesn't trust this device any more.
#[derive(Debug, Clone, PartialEq, JsObject)]
#[prop(tag = "state", rename = "HostPresence")]
pub enum Presence {
    /// This device has just begun to look for it.
    Connecting,
    /// It answers.
    Online {
        /// The way data travels to it now.
        path: Path,
        /// How long a message there and back takes, in milliseconds.
        round_trip: f64,
    },
    /// It can't be reached.
    Offline,
    /// It doesn't trust this device any more.
    NotPaired,
}

impl From<link_core::Presence> for Presence {
    fn from(presence: link_core::Presence) -> Self {
        match presence {
            link_core::Presence::Connecting => Self::Connecting,
            link_core::Presence::Online { path, round_trip } => Self::Online {
                path: path.into(),
                round_trip: round_trip.as_millis() as f64,
            },
            link_core::Presence::NotPaired => Self::NotPaired,
            // A later link-core may tell more ways apart in which a host can't be reached.
            _ => Self::Offline,
        }
    }
}

/// A host this device has joined.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct JoinedHost {
    /// Its identity, which names it in code.
    pub id: String,
    /// Its name, shown to people. The host chose it.
    pub name: String,
    /// When this device paired with it, to the second.
    pub joined: SystemTime,
    /// Whether it can be reached now, and by which path.
    pub presence: Presence,
}

impl JoinedHost {
    /// `host` as `client` sees it now.
    fn seen(client: &Client, host: link_core::JoinedHost) -> Self {
        Self {
            id: host.id.to_string(),
            name: host.name,
            joined: host.joined,
            // Forgotten just now, it is as good as offline.
            presence: client
                .presence(host.id)
                .map_or(Presence::Offline, Into::into),
        }
    }
}

/// The app's one client, once it has started.
#[derive(Debug, Clone, Default)]
struct Running {
    client: Arc<OnceCell<Arc<Client>>>,
    /// Whether the accessor of joined hosts follows it already.
    shown: Arc<AtomicBool>,
}

#[module]
impl Link {
    /// Starts this device as a client, and makes its key on the first start. When it is running or starting already,
    /// that one goes on and `options` aren't looked at.
    pub async fn start(options: ClientOptions) -> Result<(), JsError> {
        let folder = data_dir()
            .ok_or_else(|| start_failed("this app has no data folder to keep its key in"))?
            .join(STATE_FOLDER);
        let relays = options
            .relays
            .unwrap_or_default()
            .iter()
            .map(|relay| relay.parse())
            .collect::<Result<Vec<RelayUrl>, _>>()
            .map_err(|error| start_failed(format!("a relay is no address: {error}")))?;
        let config = ClientConfig {
            state_folder: folder,
            key_store: KeyStore::File,
            name: options.name,
            // Even an empty list, which leaves the hosts' relays usable; `Disabled` would not.
            relays: RelayMode::custom(relays),
            discovery: options.discovery,
        };
        let running = running();
        let first = Arc::clone(&running.client);
        off_engine(async move {
            first
                .get_or_try_init(async || Client::start(config).await.map(Arc::new))
                .await
                .map(|_| ())
        })
        .await
        .map_err(start_failed)?;
        if !running.shown.swap(true, Ordering::Relaxed) {
            keep_showing_hosts(client()?.changes());
        }
        Ok(())
    }

    /// The hosts this device has joined, the first joined at the front, each with whether it can be reached now, as an
    /// accessor that follows every change. Empty until `start` has resolved.
    pub fn hosts(_cx: &mut ModuleCx) -> Signal<Vec<JoinedHost>> {
        global()
    }

    /// The identity of the host that a pairing link leads to. Throws when the text is no pairing link.
    pub fn host_of(link: String) -> Result<String, JsError> {
        Ok(read(&link)?.host_id().to_string())
    }

    /// Joins the host that made the link. Ask the person first: anyone can make a link that leads to their own host.
    pub async fn pair(link: String) -> Result<JoinedHost, JsError> {
        let link = read(&link)?;
        let client = client()?;
        let joining = Arc::clone(&client);
        let host = off_engine(async move { joining.pair(&link).await })
            .await
            .map_err(failed)?;
        show_hosts();
        Ok(JoinedHost::seen(&client, host))
    }

    /// Finds the host that shows a short code, and has both sides prove the code to each other. Nothing is joined yet: show the
    /// person the host's name, then call its `join` or its `leave`. Each wrong code uses up one of the three tries that the
    /// host's code has.
    pub async fn find(code: String) -> Result<FoundHost, JsError> {
        let code: ShortCode = code.parse().map_err(failed::<InvalidCode>)?;
        let client = client()?;
        off_engine(async move { client.find(&code).await })
            .await
            .map(FoundHost::new)
            .map_err(failed)
    }

    /// Sends a message to a joined host on one of the app's protocols, such as `"xshell/my-app/1"`, and resolves with
    /// the whole answer, up to 16 MiB.
    pub async fn request(
        host: String,
        protocol: String,
        message: Vec<u8>,
    ) -> Result<Vec<u8>, JsError> {
        let client = client()?;
        let host = identity(&host)?;
        off_engine(async move { client.request(host, protocol.as_bytes(), &message).await })
            .await
            .map_err(failed)
    }

    /// Opens a stream to a joined host on one of the app's protocols, which stays open as long as both sides want it. The
    /// host hears of it with the first bytes that are sent.
    pub async fn open(host: String, protocol: String) -> Result<LinkStream, JsError> {
        let client = client()?;
        let host = identity(&host)?;
        off_engine(async move { client.open(host, protocol.as_bytes()).await })
            .await
            .map(LinkStream::new)
            .map_err(failed)
    }

    /// Takes a host off the list. The host keeps this device on its roster until someone revokes it there.
    pub async fn forget(host: String) -> Result<JoinedHost, JsError> {
        let client = client()?;
        let host = identity(&host)?;
        let forgetting = Arc::clone(&client);
        let forgotten = off_engine(async move { forgetting.forget(host).await })
            .await
            .map_err(failed)?;
        show_hosts();
        Ok(JoinedHost::seen(&client, forgotten))
    }
}

fn running() -> Running {
    global::<Running>().get_untracked()
}

fn client() -> Result<Arc<Client>, JsError> {
    running().client.get().cloned().ok_or_else(not_started)
}

/// Brings the accessor of joined hosts up to date.
fn show_hosts() {
    if let Ok(client) = client() {
        let hosts: Vec<JoinedHost> = client
            .hosts()
            .into_iter()
            .map(|host| JoinedHost::seen(&client, host))
            .collect();
        global().set(hosts);
    }
}

/// Brings it up to date now and on every change, for as long as the app's client is there.
fn keep_showing_hosts(mut changes: Changes) {
    show_hosts();
    // Not the caller's to end: a component may have started link.
    Owner::detached().run(|| {
        spawn(async move {
            while changes.next().await {
                show_hosts();
            }
        });
    });
}

fn read(link: &str) -> Result<PairingLink, JsError> {
    link.parse().map_err(failed::<InvalidLink>)
}

fn identity(host: &str) -> Result<EndpointId, JsError> {
    host.parse().map_err(|_| unknown_host(host))
}

/// Runs link-core's work on the runtime's threads, so that no frame waits for it. The work goes on when nobody waits
/// for it any more.
async fn off_engine<T: Send + 'static>(work: impl Future<Output = T> + Send + 'static) -> T {
    match background(work).await {
        Ok(result) => result,
        Err(error) => match error.try_into_panic() {
            Ok(panic) => std::panic::resume_unwind(panic),
            // The runtime is shutting down, and drops this future too.
            Err(_) => std::future::pending().await,
        },
    }
}
