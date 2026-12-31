//! The host role: an always-on program that keeps a roster, lets devices pair and accepts their connections.

mod code_door;
mod door;
mod inviter;
mod managing;
mod open_connections;
mod presence;

use std::{error::Error, path::PathBuf, sync::Arc, time::Duration};

use bytes::Bytes;
use http::{Request, Response};
use iroh::{Endpoint, EndpointId, RelayMode, RelayUrl, endpoint::Connection};
use tokio::sync::mpsc;
use tokio_util::{sync::CancellationToken, task::AbortOnDropHandle};
use tower_service::Service;
use tracing::warn;

use self::{door::Door, inviter::Inviter, open_connections::OpenConnections, presence::Presences};
use crate::{
    changes::{Changed, Changes},
    connection::{RESERVED_ALPNS, open_host_endpoint},
    control::{self, DevicePresence},
    discovery::{Announcement, Service as Discovery},
    exchange::{self, Body, Services},
    identity::KeyStore,
    manage::{self, Management},
    name,
    pairing::{self, CodeError, Invitation, Invitations, PairingPage},
    private_folder::{PrivateFolder, blocking},
    roster::{ChangeError, Device, Roster},
    start::StartError,
};

/// A host: it invites devices to pair, and hands the program a connection only when it comes from a device it trusts.
///
/// Its methods need a Tokio runtime. Share it between tasks in an [`Arc`].
///
/// ```no_run
/// use std::time::Duration;
///
/// use link_core::{Host, HostConfig, KeyStore, Management, iroh::RelayMode};
///
/// # async fn example() -> Result<(), Box<dyn std::error::Error>> {
/// let host = Host::start(HostConfig {
///     state_folder: "/var/lib/my-app/link".into(),
///     key_store: KeyStore::File,
///     name: "Home computer".to_owned(),
///     relays: RelayMode::custom(["https://relay.example.com".parse()?]),
///     next_relays: Vec::new(),
///     announce_locally: true,
///     discovery: None,
///     pairing_page: Some("https://my-app.example.com/pair".to_owned()),
///     management: Management::Everyone,
///     alpns: vec![b"xshell/my-app/1".to_vec()],
/// })
/// .await?;
///
/// let invitation = host.invite(Duration::from_secs(5 * 60)).await;
/// println!("Open this on your other device: {}", invitation.link());
/// if let Some(device) = invitation.paired().await {
///     println!("{} has joined", device.name);
/// }
/// while let Some(arrival) = host.accept().await {
///     println!("{} is connected", arrival.device.name);
/// }
/// # Ok(())
/// # }
/// ```
#[derive(Debug)]
pub struct Host {
    endpoint: Endpoint,
    door: Arc<Door>,
    announcement: Option<Announcement>,
    arrivals: async_channel::Receiver<DeviceConnection>,
    /// Cancelled once everything the host was doing has ended.
    ended: CancellationToken,
    _keeping: AbortOnDropHandle<()>,
}

/// What a [`Host`] starts with. link picks none of it for a program.
#[derive(Debug, Clone)]
pub struct HostConfig {
    /// The folder for this host's files, on storage that outlives the program. On Unix it must be closed to other users;
    /// link makes it when it is missing. One host or client at a time can have a folder.
    pub state_folder: PathBuf,
    /// Where the secret key is kept.
    pub key_store: KeyStore,
    /// What devices show this host as, such as "Home computer": 1 to 64 characters, none a control character.
    pub name: String,
    /// The relays it can be reached through. [`RelayMode::Default`] is iroh's public ones, which are for development.
    pub relays: RelayMode,
    /// Relays that `relays` will name later, for a move without pairing again. The host isn't reached through them yet,
    /// but every device that connects remembers them. Once all have, start the host with these as its `relays`. Usually
    /// empty.
    pub next_relays: Vec<RelayUrl>,
    /// Whether the host says on its local networks where it is, by mDNS, so that a paired device there finds it when its
    /// address has changed and no relay helps. It is announced by a name that tells nothing to who doesn't know its
    /// identity, but that stays the same on every network it is on.
    pub announce_locally: bool,
    /// The web address of the discovery service, by which devices find this host with a short code. The devices need the same
    /// one. `None` when there is none; the host then gives no short codes.
    pub discovery: Option<String>,
    /// The page of the app's own site that pairing links lead to: `https`, with no `#`. `None` when the app has no site;
    /// an invitation is then a ticket to paste.
    pub pairing_page: Option<String>,
    /// Which paired devices may manage this host from where they are.
    pub management: Management,
    /// The app's own protocols, the preferred first. None may start with `xshell/link/`.
    pub alpns: Vec<Vec<u8>>,
}

/// A connection from a device on the roster.
#[derive(Debug)]
#[non_exhaustive]
pub struct DeviceConnection {
    /// The device at the other end, as the roster had it when it connected.
    pub device: Device,
    /// The connection, to accept and open streams on. Dropping the last clone closes it.
    pub connection: Connection,
}

impl Host {
    /// Starts the host that lives in the state folder, or a new one there: the folder if it is missing, and the key if
    /// the key store holds none. The folder is held until the `Host` has stopped and is
    /// dropped.
    pub async fn start(config: HostConfig) -> Result<Self, StartError> {
        let name = name::showable(&config.name).ok_or(StartError::InvalidName)?;
        let pairing_page = match config.pairing_page {
            None => None,
            Some(address) => {
                Some(PairingPage::parse(&address).ok_or(StartError::InvalidPairingPage(address))?)
            }
        };
        let mut alpns = config.alpns;
        if let Some(reserved) = alpns.iter().find(|alpn| alpn.starts_with(RESERVED_ALPNS)) {
            let reserved = String::from_utf8_lossy(reserved).into_owned();
            return Err(StartError::ReservedAlpn(reserved));
        }
        alpns.extend(
            [pairing::ALPN, control::ALPN, exchange::ALPN, manage::ALPN].map(<[u8]>::to_vec),
        );

        let (state_folder, key_store) = (config.state_folder, config.key_store);
        let (key, roster) = blocking(move || {
            let folder = Arc::new(PrivateFolder::open(&state_folder)?);
            // The roster first: a host that can't start for it hasn't made a key yet.
            let roster = Roster::load(Arc::clone(&folder))?;
            Ok::<_, StartError>((key_store.load(&folder)?, roster))
        })
        .await?;
        let relay_map = config.relays.relay_map();
        let mut relays: Vec<RelayUrl> = relay_map.urls();
        relays.extend(config.next_relays);
        let endpoint = open_host_endpoint(key, config.relays, alpns)
            .await
            .map_err(|error| StartError::Network(error.into()))?;

        let discovery = match config.discovery {
            None => None,
            Some(address) => Some(
                Discovery::at(&address, &endpoint).ok_or(StartError::InvalidDiscovery(address))?,
            ),
        };

        let announcement = if config.announce_locally {
            // Without it the host still works for whoever knows its address.
            Announcement::start(&endpoint)
                .inspect_err(|error| warn!(%error, "the host isn't announced on the local network"))
                .ok()
        } else {
            None
        };

        let changed = Changed::new();
        let invitations = Arc::new(Invitations::default());
        let (codes, code_doors) = mpsc::channel(1);
        let door = Arc::new(Door {
            name,
            roster,
            inviter: Inviter {
                endpoint: endpoint.clone(),
                relays: relay_map,
                discovery,
                codes,
                pairing_page,
                invitations: Arc::clone(&invitations),
            },
            invitations,
            management: config.management,
            open: OpenConnections::default(),
            presences: Presences::new(changed.clone()),
            changed,
            services: Services::default(),
            endpoint: endpoint.clone(),
            relays,
        });
        // One place is enough: a connection that waits for the app waits at the door.
        let (app, arrivals) = async_channel::bounded(1);
        let ended = CancellationToken::new();
        let keeping = tokio::spawn({
            let door = Arc::clone(&door);
            let at_end = ended.clone().drop_guard();
            async move {
                door.keep(app, code_doors).await;
                drop(at_end);
            }
        });
        Ok(Self {
            endpoint,
            door,
            announcement,
            arrivals,
            ended,
            _keeping: AbortOnDropHandle::new(keeping),
        })
    }

    /// This host's identity, by which devices know it.
    pub fn id(&self) -> EndpointId {
        self.endpoint.id()
    }

    /// Offers to pair one device within `lifetime`, at most an hour. Five minutes is plenty for one person with both
    /// devices at hand.
    ///
    /// Waits up to 10 seconds for a relay, so that the link works from elsewhere. See [`Invitation::local_only`].
    pub async fn invite(&self, lifetime: Duration) -> Invitation {
        self.door.inviter.invite(lifetime).await
    }

    /// Offers to pair one device, as [`invite`](Self::invite) does, and gives the invitation a [short
    /// code](Invitation::code) too: for a device where the link can be neither scanned nor pasted. It lasts 10 minutes at
    /// most, link and all.
    ///
    /// Make one only when a person asks for it. Each opens a second way in, which anyone who watches the discovery service
    /// can see and make three guesses at.
    pub async fn invite_with_code(&self, lifetime: Duration) -> Result<Invitation, CodeError> {
        self.door.inviter.invite_with_code(lifetime).await
    }

    /// Answers the requests that devices [send](crate::Client::fetch) with `service`, from now on and in place of the one
    /// before: any `tower` service of HTTP, such as an axum `Router`. Until it is called, a request gets status 503.
    ///
    /// The [`Device`] that asks is among the request's extensions. It is on the roster; what it may do is the app's to
    /// say. When it goes away or gives the request up, the service's future or the answer's body is dropped.
    pub fn serve<S, B>(&self, service: S)
    where
        S: Service<Request<Body>, Response = Response<B>> + Clone + Send + Sync + 'static,
        S::Error: Into<Box<dyn Error + Send + Sync>>,
        S::Future: Send,
        B: http_body::Body<Data = Bytes> + Send + 'static,
        B::Error: Into<Box<dyn Error + Send + Sync>>,
    {
        self.door.services.set(service);
    }

    /// The next connection from a device on the roster, on one of the app's protocols; `None` once the host has stopped.
    /// A device that isn't on the roster never comes out here: its connection is closed with
    /// [`NOT_PAIRED`](crate::NOT_PAIRED).
    pub async fn accept(&self) -> Option<DeviceConnection> {
        self.arrivals.recv().await.ok()
    }

    /// The devices this host trusts, the one that paired first at the front.
    pub fn devices(&self) -> Vec<Device> {
        self.door.roster.devices()
    }

    /// Whether a device is there now; `None` when it isn't on the roster.
    pub fn presence(&self, id: EndpointId) -> Option<DevicePresence> {
        self.door
            .roster
            .device(id)
            .map(|_| self.door.presences.of(id))
    }

    /// Tells when [`devices`](Self::devices) or the [`presence`](Self::presence) of one has changed.
    pub fn changes(&self) -> Changes {
        self.door.changed.changes()
    }

    /// Changes the name a device is shown by. Spaces around it are dropped.
    pub async fn rename(&self, id: EndpointId, name: &str) -> Result<(), ChangeError> {
        self.door.rename(id, name).await
    }

    /// Takes a device off the roster, for good, and closes its connections: to come back it has to pair again. Returns
    /// what the roster knew of it, so that the app can delete what it kept for the device.
    pub async fn revoke(&self, id: EndpointId) -> Result<Device, ChangeError> {
        let device = self.door.roster.remove(id).await?;
        self.door.revoked(id);
        Ok(device)
    }

    /// Closes every connection and waits until the devices have been told, or a few seconds have passed. Dropping a host
    /// instead leaves them to notice by silence.
    pub async fn stop(&self) {
        if let Some(announcement) = &self.announcement {
            announcement.end();
        }
        self.door.invitations.end();
        self.endpoint.close().await;
        self.ended.cancelled().await;
    }
}
