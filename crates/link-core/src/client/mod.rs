//! The client role: an app on another device that joins hosts and connects to them.

mod found_host;
mod joined_hosts;
mod managing;
mod presence;
mod shared_connections;

use std::{error::Error, path::PathBuf, sync::Arc, time::Duration};

use bytes::Buf;
use http::{Request as HttpRequest, Response};
use iroh::{
    Endpoint, EndpointId, RelayMode,
    endpoint::{Connection, RecvStream, SendStream},
};
use tokio::time::timeout;

pub use self::{
    found_host::{FindError, FoundHost},
    joined_hosts::JoinedHost,
    managing::{HostDevice, ManageError},
    presence::Presence,
};
use self::{joined_hosts::JoinedHosts, presence::Presences, shared_connections::SharedConnections};
use crate::{
    changes::Changes,
    connection::{StreamError, open_client_endpoint},
    discovery::Service,
    exchange::{self, Body},
    identity::KeyStore,
    name,
    pairing::{self, AskError, PairingLink, Refusal, Request, ShortCode},
    private_folder::{PrivateFolder, PrivateFolderError, blocking},
    roster::Platform,
    start::StartError,
};

/// How long reaching a host may take, to pair, for a request or for a stream. Without a limit of its own, a person would
/// wait on iroh's.
const REACH: Duration = Duration::from_secs(20);

/// A client: it joins hosts with a pairing link or a short code, remembers them, connects to them, and knows which can be
/// reached.
///
/// From its start it stays in touch with every joined host, on a connection of its own beside the app's.
///
/// Its methods need a Tokio runtime.
///
/// ```no_run
/// use link_core::{Client, ClientConfig, KeyStore, PairingLink, iroh::RelayMode};
///
/// # async fn example(pasted: &str) -> Result<(), Box<dyn std::error::Error>> {
/// let client = Client::start(ClientConfig {
///     state_folder: "/home/aning/.local/state/my-app/link".into(),
///     key_store: KeyStore::File,
///     name: "Aning's laptop".to_owned(),
///     relays: RelayMode::custom(["https://relay.example.com".parse()?]),
///     discovery: None,
/// })
/// .await?;
///
/// let link: PairingLink = pasted.parse()?;
/// let host = client.pair(&link).await?;
/// let request = http::Request::get("/tasks").body(String::new())?;
/// let answer = client.fetch(host.id, request).await?;
/// println!("{}: {:?}", answer.status(), answer.into_body().bytes().await?);
/// # Ok(())
/// # }
/// ```
#[derive(Debug)]
pub struct Client {
    endpoint: Endpoint,
    name: String,
    hosts: JoinedHosts,
    presences: Arc<Presences>,
    connections: SharedConnections,
    discovery: Option<Service>,
}

/// What a [`Client`] starts with. link picks none of it for a program.
#[derive(Debug, Clone)]
pub struct ClientConfig {
    /// The folder for this client's files. On Unix it must be closed to other users; link makes it when it is missing.
    /// One host or client at a time can have a folder.
    pub state_folder: PathBuf,
    /// Where the secret key is kept.
    pub key_store: KeyStore,
    /// What hosts show this device as, such as "Aning's phone": 1 to 64 characters, none a control character.
    pub name: String,
    /// The relays this device can be reached through. It reaches a host through the host's, except with
    /// [`RelayMode::Disabled`], which leaves only direct paths; for hosts' relays and none of its own, pass an empty
    /// [`RelayMode::custom`]. [`RelayMode::Default`] is iroh's public ones, which are for development.
    pub relays: RelayMode,
    /// The web address of the discovery service, by which this device finds a host with a short code. It has to be the
    /// host's. `None` when there is none, and then hosts are joined by link alone.
    pub discovery: Option<String>,
}

/// Why a device couldn't join a host.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum PairError {
    /// Another device has paired with this link, or this one has and was revoked since.
    #[error("this invitation has already been used")]
    Used,
    /// The link wasn't used in time.
    #[error("this invitation has expired")]
    Expired,
    /// The host has no such invitation: it was cancelled, or the host has restarted since.
    #[error("the host doesn't know this invitation, so it needs a new one")]
    Unknown,
    /// The host didn't answer in time, or the connection was lost before it did.
    #[error("the host can't be reached: {0}")]
    Unreachable(#[source] Box<dyn Error + Send + Sync>),
    /// The host couldn't save the pairing. The link still works.
    #[error("the host couldn't save the pairing")]
    HostFailed,
    /// The host's answer makes no sense to this version of link.
    #[error("the host gave an answer that this version doesn't understand")]
    NotUnderstood,
    /// The host trusts this device now, but the joined hosts couldn't be written. Pair again with the same link.
    #[error("the host could not be saved: {0}")]
    NotSaved(#[source] Box<dyn Error + Send + Sync>),
}

/// Why a client has no connection to a host.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum ConnectError {
    /// This device hasn't joined a host with this identity.
    #[error("no joined host has the identity {0}")]
    UnknownHost(EndpointId),
    /// No connection could be made.
    #[error("the host can't be reached: {0}")]
    Unreachable(#[source] iroh::endpoint::ConnectError),
}

/// Why a host wasn't forgotten. Nothing has changed when it is returned.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum ForgetError {
    /// This device hasn't joined a host with this identity.
    #[error("no joined host has the identity {0}")]
    UnknownHost(EndpointId),
    /// The file of joined hosts couldn't be written.
    #[error("the joined hosts could not be saved: {0}")]
    NotSaved(#[source] Box<dyn Error + Send + Sync>),
}

impl From<PrivateFolderError> for ForgetError {
    fn from(error: PrivateFolderError) -> Self {
        Self::NotSaved(error.into())
    }
}

impl Client {
    /// Starts the client that lives in the state folder, or a new one there: the folder if it is missing, and the key if
    /// the key store holds none. The folder is held until the `Client` has stopped and
    /// is dropped.
    pub async fn start(config: ClientConfig) -> Result<Self, StartError> {
        let name = name::showable(&config.name).ok_or(StartError::InvalidName)?;
        let (state_folder, key_store) = (config.state_folder, config.key_store);
        let (key, hosts) = blocking(move || {
            let folder = Arc::new(PrivateFolder::open(&state_folder)?);
            // The hosts first: a client that can't start for them hasn't made a key yet.
            let hosts = JoinedHosts::load(Arc::clone(&folder))?;
            Ok::<_, StartError>((key_store.load(&folder)?, hosts))
        })
        .await?;
        let endpoint = open_client_endpoint(key, config.relays)
            .await
            .map_err(|error| StartError::Network(error.into()))?;
        let discovery = match config.discovery {
            None => None,
            Some(address) => Some(
                Service::at(&address, &endpoint).ok_or(StartError::InvalidDiscovery(address))?,
            ),
        };
        let presences = Arc::new(Presences::new(endpoint.clone(), hosts.downgrade()));
        for host in hosts.hosts() {
            presences.follow(host.id);
        }
        Ok(Self {
            endpoint,
            name,
            hosts,
            presences,
            connections: SharedConnections::default(),
            discovery,
        })
    }

    /// This device's identity.
    pub fn id(&self) -> EndpointId {
        self.endpoint.id()
    }

    /// Joins the host that made `link`.
    ///
    /// Ask the person before calling it: anyone can make a link that leads to their own host. When the host's answer was
    /// lost, calling it again with the same link is safe.
    pub async fn pair(&self, link: &PairingLink) -> Result<JoinedHost, PairError> {
        let ticket = link.ticket();
        let reach = self.endpoint.connect(ticket.host.clone(), pairing::ALPN);
        let connection = timeout(REACH, reach)
            .await
            .map_err(|elapsed| PairError::Unreachable(elapsed.into()))?
            .map_err(|error| PairError::Unreachable(error.into()))?;
        let request = Request {
            secret: ticket.secret,
            name: self.name.clone(),
            platform: Platform::current(),
        };
        let name = pairing::ask(&connection, &request).await?;
        // It goes to screens and terminals, and comes from outside.
        let name = name::showable(&name).ok_or(PairError::NotUnderstood)?;
        let host = JoinedHost::new(name, ticket.host.clone());
        self.hosts
            .add(host.clone())
            .await
            .map_err(|error| PairError::NotSaved(error.into()))?;
        self.presences.follow(host.id);
        Ok(host)
    }

    /// Finds the host that shows `code`, through the discovery service, and has both sides prove the code to each other.
    /// Nothing is joined yet: show the person the host's [name](FoundHost::name), and [join](FoundHost::join) on their yes.
    ///
    /// Each call with a wrong code uses up one of the three tries that the host's code has.
    pub async fn find(&self, code: &ShortCode) -> Result<FoundHost, FindError> {
        let service = self.discovery.as_ref().ok_or(FindError::NoDiscovery)?;
        let met = found_host::find(&self.endpoint, service, code).await?;
        Ok(FoundHost::new(
            met,
            self.name.clone(),
            self.hosts.downgrade(),
            Arc::downgrade(&self.presences),
        ))
    }

    /// The hosts this device has joined, the first joined at the front.
    pub fn hosts(&self) -> Vec<JoinedHost> {
        self.hosts.hosts()
    }

    /// Whether a joined host can be reached now; `None` when this device hasn't joined it.
    pub fn presence(&self, host: EndpointId) -> Option<Presence> {
        self.presences.of(host)
    }

    /// Tells when [`hosts`](Self::hosts) or the [`presence`](Self::presence) of one has changed.
    pub fn changes(&self) -> Changes {
        self.presences.changes()
    }

    /// Connects to a joined host on one of the app's protocols, directly or through a relay. The connection is the
    /// caller's own; [`fetch`](Self::fetch) and [`open`](Self::open) need none.
    ///
    /// A host that doesn't trust this device any more closes the connection with [`NOT_PAIRED`](crate::NOT_PAIRED),
    /// which can come just after this has returned it.
    pub async fn connect(&self, host: EndpointId, alpn: &[u8]) -> Result<Connection, ConnectError> {
        let host = self
            .hosts
            .host(host)
            .ok_or(ConnectError::UnknownHost(host))?;
        let connection = self
            .endpoint
            .connect(host.address(), alpn)
            .await
            .map_err(ConnectError::Unreachable)?;
        self.presences.look_now(host.id);
        Ok(connection)
    }

    /// Opens a stream to a joined host on one of the app's protocols, for as long as both sides want it. The host hears
    /// of it with the first bytes that are sent.
    ///
    /// All streams to a host on the same protocol share one connection, made for the first of them. Turn an
    /// error of iroh's on the stream into a [`StreamError`] to learn whether the host still trusts this device.
    pub async fn open(
        &self,
        host: EndpointId,
        alpn: &[u8],
    ) -> Result<(SendStream, RecvStream), StreamError> {
        Ok(self.shared(host, alpn).await?.open_bi().await?)
    }

    /// Sends an HTTP request to a joined host, for the service it [serves](crate::Host::serve), and returns the answer
    /// once its head has arrived; the [`Body`] is read after that, as it comes. It waits for the answer as long as the
    /// connection lasts.
    ///
    /// The request goes on a stream of its own, so one that takes long holds up no other. Of its address, only the path
    /// and the query count. What the host's app says, a refusal included, is a status; an error means that there was no
    /// answer. After [`StreamError::Interrupted`] the host may have acted on the request all the same.
    pub async fn fetch<B>(
        &self,
        host: EndpointId,
        request: HttpRequest<B>,
    ) -> Result<Response<Body>, StreamError>
    where
        B: http_body::Body + Send + 'static,
        B::Data: Buf + Send,
        B::Error: Into<Box<dyn Error + Send + Sync>>,
    {
        let connection = self.shared(host, exchange::ALPN).await?;
        exchange::send(connection, request).await
    }

    /// The connection to a joined host that all streams on `alpn` share, made for the first of them.
    async fn shared(&self, host: EndpointId, alpn: &[u8]) -> Result<Connection, StreamError> {
        let losses = || self.presences.losses(host);
        let connect = self.connect(host, alpn);
        // The limit includes the wait for another call that is connecting. Else calls to a lost host would fail one by
        // one.
        timeout(REACH, self.connections.get(host, alpn, losses, connect))
            .await
            .map_err(|elapsed| StreamError::Unreachable(elapsed.into()))?
            .map_err(|error| match error {
                ConnectError::UnknownHost(id) => StreamError::UnknownHost(id),
                ConnectError::Unreachable(error) => StreamError::Unreachable(error.into()),
            })
    }

    /// Takes a host off the list and returns it. Open connections and streams stay, and the host keeps this device on its
    /// roster until someone revokes it there.
    pub async fn forget(&self, host: EndpointId) -> Result<JoinedHost, ForgetError> {
        let gone = self.hosts.remove(host).await?;
        self.presences.unfollow(host);
        self.connections.forget(host);
        Ok(gone)
    }

    /// Closes every connection and waits until the hosts have been told, or a few seconds have passed.
    pub async fn stop(&self) {
        self.presences.end();
        self.endpoint.close().await;
        // So that the folder is free once the client is dropped.
        self.hosts.at_rest().await;
    }
}

impl From<AskError> for PairError {
    fn from(error: AskError) -> Self {
        match error {
            AskError::Refused(refusal) => match refusal {
                Refusal::Used => Self::Used,
                Refusal::Expired => Self::Expired,
                Refusal::Unknown => Self::Unknown,
                Refusal::Failed => Self::HostFailed,
                // This version checks its own name before it starts, so the host has other rules. The others are about a
                // code, which is proved before anything is joined.
                Refusal::Name | Refusal::Wrong | Refusal::Void | Refusal::Other => {
                    Self::NotUnderstood
                }
            },
            AskError::Lost(error) => Self::Unreachable(error),
            AskError::NotUnderstood => Self::NotUnderstood,
        }
    }
}
