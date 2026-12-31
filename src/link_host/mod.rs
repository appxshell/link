//! `LinkHost`, as TSX sees it: starting as a host, invitations, the devices with their presence, and what they send.

mod invitation;
mod requests;
mod streams;

use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, SystemTime},
};

use async_channel::Receiver;
use link_core::{
    Changes, DevicePresence as CorePresence, Host, HostConfig, KeyStore, Management, StartError,
    iroh::{EndpointId, RelayMode},
};
use nsh_core::prelude::*;
use tokio::{sync::Mutex, task::JoinHandle};

pub use self::{invitation::LinkInvitation, requests::IncomingRequest, streams::IncomingStream};
use self::{
    requests::{Asked, Requests},
    streams::Arrival,
};
use crate::{
    failure::{failed, not_started, start_failed, unknown_device},
    link::Path,
    role::{Role, Running, off_engine, relays, state_folder},
};

/// The folder in the app's data folder that is the host's. The client has another, since the two are two devices.
const STATE_FOLDER: &str = "link-host";

/// How long an invitation lasts when the app doesn't say.
const INVITATION: f64 = 5.0;

/// Lets a person's other devices connect to this app, as their host.
#[module]
pub struct LinkHost;

/// How `LinkHost.start` starts this host.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct HostOptions {
    /// What devices show this host as, such as "Aning's Mac": 1 to 64 characters, none a control character.
    pub name: String,
    /// The relays it can be reached through (default: none). Without one, only devices that can reach this computer
    /// directly connect, usually those on the same network.
    pub relays: Option<Vec<String>>,
    /// Relays that `relays` will name later, which devices remember as they connect, so that they still find this host
    /// after the move (default: none).
    pub next_relays: Option<Vec<String>>,
    /// The web address of the discovery service, for short codes (default: none). The devices need the same one.
    pub discovery: Option<String>,
    /// The page of the app's own site that pairing links lead to: `https`, with no `#` (default: none, and an invitation
    /// is a text to paste).
    pub pairing_page: Option<String>,
    /// Whether paired devices on the same network can find this computer when its address has changed (default: true).
    pub announce_locally: Option<bool>,
    /// Whether paired devices may list this host's devices, invite others, rename and revoke, from where they are (default:
    /// true).
    pub managed_by_devices: Option<bool>,
    /// The app's own protocols, for `accept`, such as `"xshell/my-app/1"` (default: none).
    pub protocols: Option<Vec<String>>,
}

/// How `LinkHost.invite` and `Link.inviteTo` make an invitation.
#[derive(Debug, Clone, Default, PartialEq, JsObject)]
pub struct InvitationOptions {
    /// How long it lasts (default: 5), at most 60, and 10 with a code.
    pub minutes: Option<f64>,
    /// Whether it has a short code too, to type where the link can be neither scanned nor pasted (default: false). It
    /// needs a relay and `discovery`.
    pub code: Option<bool>,
}

impl InvitationOptions {
    pub(crate) fn lifetime(&self) -> Result<Duration, JsError> {
        Duration::try_from_secs_f64(self.minutes.unwrap_or(INVITATION) * 60.0)
            .map_err(|error| JsError::Range(format!("minutes: {error}")))
    }

    pub(crate) fn with_code(&self) -> bool {
        self.code.unwrap_or(false)
    }
}

/// The system a device runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum)]
#[prop(rename = "DevicePlatform")]
pub enum Platform {
    /// Android.
    Android,
    /// iOS and iPadOS.
    Ios,
    /// Linux.
    Linux,
    /// macOS.
    Macos,
    /// Windows.
    Windows,
    /// One this version doesn't know.
    Unknown,
}

impl From<link_core::Platform> for Platform {
    fn from(platform: link_core::Platform) -> Self {
        match platform {
            link_core::Platform::Android => Self::Android,
            link_core::Platform::Ios => Self::Ios,
            link_core::Platform::Linux => Self::Linux,
            link_core::Platform::Macos => Self::Macos,
            link_core::Platform::Windows => Self::Windows,
            _ => Self::Unknown,
        }
    }
}

/// Whether a device is there now.
#[derive(Debug, Clone, PartialEq, JsObject)]
#[prop(tag = "state")]
pub enum DevicePresence {
    /// It is connected.
    Online {
        /// The way data travels to it now.
        path: Path,
        /// How long a message there and back takes, in milliseconds.
        round_trip: f64,
    },
    /// It isn't.
    Offline,
}

/// A device that has paired with this host.
#[derive(Debug, Clone, PartialEq, JsObject)]
#[prop(rename = "PairedDevice")]
pub struct Device {
    /// Its identity, which names it in code.
    pub id: String,
    /// Its name, shown to people.
    pub name: String,
    /// Its system.
    pub platform: Platform,
    /// When it paired, to the second.
    pub joined: SystemTime,
    /// When a connection of its last began or ended; `null` when it hasn't connected since it paired.
    pub last_online: Option<SystemTime>,
    /// Whether it is there now, and by which path.
    pub presence: DevicePresence,
}

impl Device {
    /// `device` as `host` sees it now.
    fn seen(host: &Host, device: link_core::Device) -> Self {
        // Revoked just now, it is as good as offline.
        let presence = host.presence(device.id).unwrap_or(CorePresence::Offline);
        Self::new(device, presence)
    }

    pub(crate) fn new(device: link_core::Device, presence: CorePresence) -> Self {
        Self {
            presence: match presence {
                CorePresence::Online { path, round_trip } => DevicePresence::Online {
                    path: path.into(),
                    round_trip: round_trip.as_millis() as f64,
                },
                CorePresence::Offline => DevicePresence::Offline,
            },
            id: device.id.to_string(),
            name: device.name,
            platform: device.platform.into(),
            joined: device.joined,
            last_online: device.last_online,
        }
    }
}

/// The app's host while it runs, and what waits for the app.
struct Hosting {
    host: Arc<Host>,
    asked: Receiver<Asked>,
    requests: Requests,
    /// Whether the app takes requests.
    serving: AtomicBool,
    arrivals: Receiver<Arrival>,
    /// Takes the devices' streams until the host has stopped.
    accepting: Mutex<Option<JoinHandle<()>>>,
}

impl Hosting {
    async fn start(config: HostConfig) -> Result<Self, StartError> {
        let host = Arc::new(Host::start(config).await?);
        // One place each: what waits for the app waits with the device that sent it.
        let (requests, asked) = async_channel::bounded(1);
        let (streams, arrivals) = async_channel::bounded(1);
        let accepting = tokio::spawn(streams::accept(Arc::clone(&host), streams));
        Ok(Self {
            host,
            asked,
            requests: Requests(requests),
            serving: AtomicBool::new(false),
            arrivals,
            accepting: Mutex::new(Some(accepting)),
        })
    }
}

impl Running for Hosting {
    async fn stop(&self) {
        // First, so that nobody waits for more.
        self.asked.close();
        self.arrivals.close();
        self.host.stop().await;
        if let Some(accepting) = self.accepting.lock().await.take() {
            // It ends with the host, and a panic there is in the log already.
            let _ = accepting.await;
        }
    }
}

#[module]
impl LinkHost {
    /// Starts this app as a host, and makes its key on the first start. It is there for its devices until `stop`, or until
    /// the app ends. When it is running or starting already, that one goes on and `options` aren't looked at.
    pub async fn start(options: HostOptions) -> Result<(), JsError> {
        let next_relays = relays(options.next_relays)?;
        let relays = relays(options.relays)?;
        let protocols = options.protocols.unwrap_or_default();
        let config = HostConfig {
            state_folder: state_folder(STATE_FOLDER)?,
            key_store: KeyStore::File,
            name: options.name,
            relays: if relays.is_empty() {
                RelayMode::Disabled
            } else {
                RelayMode::custom(relays)
            },
            next_relays,
            announce_locally: options.announce_locally.unwrap_or(true),
            discovery: options.discovery,
            pairing_page: options.pairing_page,
            management: if options.managed_by_devices.unwrap_or(true) {
                Management::Everyone
            } else {
                Management::Nobody
            },
            alpns: protocols.into_iter().map(String::into_bytes).collect(),
        };
        let new = role()
            .start(Hosting::start(config))
            .await
            .map_err(start_failed)?;
        if new {
            keep_showing_devices(hosting()?.host.changes());
        }
        Ok(())
    }

    /// Stops this host, and resolves once its devices have been told and `start` can be called again. They stay paired, and
    /// `devices` is empty meanwhile. Invitations end.
    pub async fn stop() {
        role().stop().await;
        global::<Vec<Device>>().set(Vec::new());
    }

    /// This host's identity, by which devices know it.
    pub async fn id() -> Result<String, JsError> {
        Ok(hosting()?.host.id().to_string())
    }

    /// Offers to pair one device. When the host has relays, it waits up to 10 seconds for one, so that the link works from
    /// elsewhere.
    pub async fn invite(options: Option<InvitationOptions>) -> Result<LinkInvitation, JsError> {
        let options = options.unwrap_or_default();
        let lifetime = options.lifetime()?;
        let host = Arc::clone(&hosting()?.host);
        off_engine(async move {
            if options.with_code() {
                host.invite_with_code(lifetime).await
            } else {
                Ok(host.invite(lifetime).await)
            }
        })
        .await
        .map(LinkInvitation::new)
        .map_err(failed)
    }

    /// The devices that have paired with this host, the first at the front, each with whether it is there now, as an
    /// accessor that follows every change. Empty until `start` has resolved, and after `stop`.
    pub fn devices(_cx: &mut ModuleCx) -> Signal<Vec<Device>> {
        global()
    }

    /// Changes the name a device is shown by: 1 to 64 characters, none a control character.
    pub async fn rename(device: String, name: String) -> Result<(), JsError> {
        let id = identity(&device)?;
        let host = Arc::clone(&hosting()?.host);
        off_engine(async move { host.rename(id, &name).await })
            .await
            .map_err(failed)?;
        show_devices();
        Ok(())
    }

    /// Takes a device off the list, for good, and closes its connections: to come back it has to pair again.
    pub async fn revoke(device: String) -> Result<Device, JsError> {
        let id = identity(&device)?;
        let host = Arc::clone(&hosting()?.host);
        let revoking = Arc::clone(&host);
        let revoked = off_engine(async move { revoking.revoke(id).await })
            .await
            .map_err(failed)?;
        show_devices();
        Ok(Device::seen(&host, revoked))
    }

    /// The next request, for `LinkHost.serve` in `src/http.ts`; `null` once the host has stopped. Requests are taken from
    /// the first call on.
    pub async fn next_request() -> Result<Option<Instance<IncomingRequest>>, JsError> {
        let hosting = hosting()?;
        if !hosting.serving.swap(true, Ordering::Relaxed) {
            hosting.host.serve(hosting.requests.clone());
        }
        let asked = hosting.asked.clone();
        // Held on to, it would keep the host from stopping.
        drop(hosting);
        let Ok(asked) = asked.recv().await else {
            return Ok(None);
        };
        // The host has stopped just now.
        let Some(hosting) = role().get() else {
            return Ok(None);
        };
        Ok(Some(Instance::new(IncomingRequest::new(
            &hosting.host,
            asked,
        ))))
    }

    /// The next stream that a device has opened on one of the app's `protocols`; `null` once the host has stopped. A
    /// stream waits, with its device held back, until the app asks for it.
    pub async fn accept() -> Result<Option<Instance<IncomingStream>>, JsError> {
        let arrivals = hosting()?.arrivals.clone();
        loop {
            let Ok(arrival) = arrivals.recv().await else {
                return Ok(None);
            };
            let Some(hosting) = role().get() else {
                return Ok(None);
            };
            if let Some(stream) = IncomingStream::new(&hosting.host, arrival) {
                return Ok(Some(Instance::new(stream)));
            }
        }
    }
}

fn role() -> Role<Hosting> {
    global::<Role<Hosting>>().get_untracked()
}

fn hosting() -> Result<Arc<Hosting>, JsError> {
    role().get().ok_or_else(|| not_started("LinkHost"))
}

/// Brings the accessor of devices up to date.
fn show_devices() {
    if let Ok(hosting) = hosting() {
        let devices: Vec<Device> = hosting
            .host
            .devices()
            .into_iter()
            .map(|device| Device::seen(&hosting.host, device))
            .collect();
        global().set(devices);
    }
}

/// Brings it up to date now and on every change, for as long as this host is there.
fn keep_showing_devices(mut changes: Changes) {
    show_devices();
    // Not the caller's to end: a component may have started the host.
    Owner::detached().run(|| {
        spawn(async move {
            while changes.next().await {
                show_devices();
            }
        });
    });
}

pub(crate) fn identity(device: &str) -> Result<EndpointId, JsError> {
    device.parse().map_err(|_| unknown_device(device))
}
