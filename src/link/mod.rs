//! `Link`, as TSX sees it: starting as a client, pairing, joined hosts and requests.
//!
//! link-core does the work on the runtime's threads. What is here turns TSX's values into its own and back, and keeps the
//! app's one client.

mod failure;

use std::{sync::Arc, time::SystemTime};

use link_core::{
    Client, ClientConfig, InvalidLink, KeyStore, PairingLink,
    iroh::{EndpointId, RelayMode, RelayUrl},
};
use nsh_core::prelude::*;
use tokio::sync::OnceCell;

use self::failure::{failed, not_started, start_failed, unknown_host};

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
}

impl From<link_core::JoinedHost> for JoinedHost {
    fn from(host: link_core::JoinedHost) -> Self {
        Self {
            id: host.id.to_string(),
            name: host.name,
            joined: host.joined,
        }
    }
}

/// The app's one client, once it has started.
#[derive(Debug, Clone, Default)]
struct Running(Arc<OnceCell<Arc<Client>>>);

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
        };
        let running = running();
        off_engine(async move {
            running
                .0
                .get_or_try_init(async || Client::start(config).await.map(Arc::new))
                .await
                .map(|_| ())
        })
        .await
        .map_err(start_failed)?;
        show_hosts();
        Ok(())
    }

    /// The hosts this device has joined, the first joined at the front, as an accessor that follows every change. Empty
    /// until `start` has resolved.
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
        let host = off_engine(async move { client.pair(&link).await }).await;
        show_hosts();
        Ok(host.map_err(failed)?.into())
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

    /// Takes a host off the list. The host keeps this device on its roster until someone revokes it there.
    pub async fn forget(host: String) -> Result<JoinedHost, JsError> {
        let client = client()?;
        let host = identity(&host)?;
        let forgotten = off_engine(async move { client.forget(host).await }).await;
        show_hosts();
        Ok(forgotten.map_err(failed)?.into())
    }
}

fn running() -> Running {
    global::<Running>().get_untracked()
}

fn client() -> Result<Arc<Client>, JsError> {
    running().0.get().cloned().ok_or_else(not_started)
}

/// Brings the accessor of joined hosts up to date.
fn show_hosts() {
    if let Ok(client) = client() {
        let hosts: Vec<JoinedHost> = client.hosts().into_iter().map(Into::into).collect();
        global().set(hosts);
    }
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
