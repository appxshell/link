//! `Link`, as TSX sees it: starting as a client, pairing by link and by short code, joined hosts with their presence,
//! requests and streams. `src/http.ts` is the last of it: there requests get NSH's own `Request` and `Response`.
//!
//! link-core does the work on the runtime's threads. What is here turns TSX's values into its own and back, and keeps the
//! app's one client.

mod found_host;

use std::{sync::Arc, time::SystemTime};

use link_core::{
    Changes, Client, ClientConfig, DevicePresence, InvalidCode, InvalidLink, KeyStore, PairingLink,
    ShortCode,
    iroh::{EndpointId, RelayMode},
};
use nsh_core::prelude::*;

pub use self::found_host::FoundHost;
use crate::{
    exchange::{Exchange, RequestHead},
    failure::{failed, not_started, start_failed, unknown_host},
    link_host::{self, Device, InvitationOptions, LinkInvitation},
    role::{Role, Running, off_engine, relays, state_folder},
    stream::LinkStream,
};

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
#[prop(rename = "LinkPath")]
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

impl Running for Client {
    async fn stop(&self) {
        self.stop().await;
    }
}

#[module]
impl Link {
    /// Starts this device as a client, and makes its key on the first start. When it is running or starting already,
    /// that one goes on and `options` aren't looked at.
    pub async fn start(options: ClientOptions) -> Result<(), JsError> {
        let config = ClientConfig {
            state_folder: state_folder(STATE_FOLDER)?,
            key_store: KeyStore::File,
            name: options.name,
            // Even an empty list, which leaves the hosts' relays usable; `Disabled` would not.
            relays: RelayMode::custom(relays(options.relays)?),
            discovery: options.discovery,
        };
        let new = role()
            .start(Client::start(config))
            .await
            .map_err(start_failed)?;
        if new {
            keep_showing_hosts(client()?.changes());
        }
        Ok(())
    }

    /// Stops this device, and resolves once its hosts have been told and `start` can be called again. The joined hosts stay
    /// joined, and `hosts` is empty meanwhile.
    pub async fn stop() {
        role().stop().await;
        global::<Vec<JoinedHost>>().set(Vec::new());
    }

    /// This device's identity, by which its hosts know it.
    pub async fn id() -> Result<String, JsError> {
        Ok(client()?.id().to_string())
    }

    /// The hosts this device has joined, the first joined at the front, each with whether it can be reached now, as an
    /// accessor that follows every change. Empty until `start` has resolved, and after `stop`.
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

    /// The start of a request to a joined host, for `Link.fetch` in `src/http.ts`.
    pub async fn exchange(host: String, head: RequestHead) -> Result<Exchange, JsError> {
        Exchange::new(client()?, identity(&host)?, head)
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

    /// The devices that a joined host trusts, the first at the front, as they are now. This device is among them, by its
    /// `id`. Read them again after a change.
    pub async fn devices_of(host: String) -> Result<Vec<Device>, JsError> {
        let client = client()?;
        let host = identity(&host)?;
        let devices = off_engine(async move { client.devices_of(host).await })
            .await
            .map_err(failed)?;
        Ok(devices
            .into_iter()
            .map(|seen| Device::new(seen.device, seen.presence))
            .collect())
    }

    /// Has a joined host offer to pair one more device. The host holds the invitation, so it stays good when this device
    /// goes offline.
    pub async fn invite_to(
        host: String,
        options: Option<InvitationOptions>,
    ) -> Result<LinkInvitation, JsError> {
        let client = client()?;
        let host = identity(&host)?;
        let options = options.unwrap_or_default();
        let lifetime = options.lifetime()?;
        off_engine(async move { client.invite_to(host, lifetime, options.with_code()).await })
            .await
            .map(LinkInvitation::new)
            .map_err(failed)
    }

    /// Changes the name that a joined host shows a device by: 1 to 64 characters, none a control character.
    pub async fn rename_on(host: String, device: String, name: String) -> Result<(), JsError> {
        let client = client()?;
        let (host, device) = (identity(&host)?, link_host::identity(&device)?);
        off_engine(async move { client.rename_on(host, device, &name).await })
            .await
            .map_err(failed)
    }

    /// Takes a device off a joined host's list, for good, and has its connections closed: to come back it has to pair again.
    /// It may be this one.
    pub async fn revoke_on(host: String, device: String) -> Result<Device, JsError> {
        let client = client()?;
        let (host, device) = (identity(&host)?, link_host::identity(&device)?);
        off_engine(async move { client.revoke_on(host, device).await })
            .await
            .map(|device| Device::new(device, DevicePresence::Offline))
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

fn role() -> Role<Client> {
    global::<Role<Client>>().get_untracked()
}

fn client() -> Result<Arc<Client>, JsError> {
    role().get().ok_or_else(|| not_started("Link"))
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
