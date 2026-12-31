//! Who gets in: every connection that reaches a host passes here, and only a device on the roster gets further.

use std::{pin::pin, sync::Arc, time::Duration};

use async_channel::Sender;
use iroh::{
    Endpoint, EndpointId, RelayUrl,
    endpoint::{Connection, Incoming},
};
use tokio::{select, sync::mpsc, task::JoinSet, time::timeout};
use tracing::{debug, warn};

use super::{
    DeviceConnection, code_door::CodeDoor, inviter::Inviter, open_connections::OpenConnections,
    presence::Presences,
};
use crate::{
    changes::Changed,
    connection::NOT_PAIRED,
    control,
    exchange::{self, Services},
    manage::{self, Management},
    pairing::{self, Answer, Claimed, Invitations, Refusal, Request},
    roster::{ChangeError, Roster},
};

/// How long a connection may take to be made. Anyone can start one.
pub(super) const HANDSHAKE: Duration = Duration::from_secs(30);

/// What a host's door knows. The host shares it.
#[derive(Debug)]
pub(super) struct Door {
    /// The host's name, which it tells a device that pairs.
    pub(super) name: String,
    pub(super) roster: Roster,
    pub(super) invitations: Arc<Invitations>,
    pub(super) inviter: Inviter,
    /// Which devices may manage the host.
    pub(super) management: Management,
    pub(super) open: OpenConnections,
    pub(super) presences: Presences,
    /// Tells the program of changes to the roster and to who is there.
    pub(super) changed: Changed,
    /// What answers the devices' requests.
    pub(super) services: Services,
    pub(super) endpoint: Endpoint,
    /// The relays devices are told of: those the host may be at, and those it will move to.
    pub(super) relays: Vec<RelayUrl>,
}

impl Door {
    /// Answers all who come until the endpoint closes and the last of them has left. Devices on the roster go to `app`. Keeps
    /// the doors that `codes` brings open too, each for as long as its code lasts.
    pub(super) async fn keep(
        self: Arc<Self>,
        app: Sender<DeviceConnection>,
        mut codes: mpsc::Receiver<CodeDoor>,
    ) {
        let mut visitors = JoinSet::new();
        loop {
            select! {
                incoming = self.endpoint.accept() => match incoming {
                    Some(incoming) => {
                        let (door, app) = (Arc::clone(&self), app.clone());
                        visitors.spawn(async move { door.answer(incoming, &app).await });
                    }
                    None => break,
                },
                Some(code) = codes.recv() => {
                    visitors.spawn(code.keep(Arc::clone(&self)));
                }
                // Lets go of those that have left.
                Some(_) = visitors.join_next() => {}
            }
        }
        // Not cut off: one of them may be a device whose pairing is being saved.
        while visitors.join_next().await.is_some() {}
    }

    async fn answer(self: &Arc<Self>, incoming: Incoming, app: &Sender<DeviceConnection>) {
        match timeout(HANDSHAKE, async { incoming.await }).await {
            Ok(Ok(connection)) if connection.alpn() == pairing::ALPN => {
                self.pair(connection).await;
            }
            Ok(Ok(connection)) => self.admit(connection, app).await,
            Ok(Err(error)) => debug!(%error, "a connection failed before it was made"),
            Err(_) => debug!("a connection took too long to be made"),
        }
    }

    /// Stays with a device's connection to the end: link's own answers it on the control and management protocols, the
    /// app's service on HTTP, and the app gets it on the others. Anyone else's is closed.
    async fn admit(self: &Arc<Self>, connection: Connection, app: &Sender<DeviceConnection>) {
        let id = connection.remote_id();
        let mut closed = pin!(connection.weak_handle().closed());
        // Before the look at the roster: a device that is revoked in between is then found among the open ones.
        let _place = self.open.add(&connection);
        let Some(device) = self.roster.device(id) else {
            debug!(%id, "closed the connection of a device that isn't on the roster");
            connection.close(NOT_PAIRED, b"not paired");
            return;
        };
        self.seen(id).await;
        if connection.alpn() == control::ALPN {
            let visit = self.presences.begin(id);
            let online = |path, round_trip| visit.show(path, round_trip);
            let keeping = control::keep(&connection, &self.endpoint, &self.relays, online);
            if let Err(error) = keeping.await {
                debug!(%id, %error, "a device's control connection ended");
            }
            drop(visit);
            return self.seen(id).await;
        }
        if connection.alpn() == exchange::ALPN {
            self.services
                .answer(&connection, || self.roster.device(id))
                .await;
            return self.seen(id).await;
        }
        if connection.alpn() == manage::ALPN {
            self.manage(&connection).await;
            return self.seen(id).await;
        }
        select! {
            sent = app.send(DeviceConnection { device, connection }) => {
                if sent.is_ok() {
                    closed.await;
                }
            }
            // The device left before the app had time for it.
            _ = &mut closed => {}
        }
        self.seen(id).await;
    }

    async fn seen(&self, id: EndpointId) {
        match self.roster.seen(id).await {
            Ok(()) => self.changed.tell(),
            // Revoked meanwhile.
            Err(ChangeError::UnknownDevice(_)) => {}
            // Not worth refusing the device for.
            Err(error) => warn!(%error, "when the device was last online is lost"),
        }
    }

    pub(super) async fn rename(&self, id: EndpointId, name: &str) -> Result<(), ChangeError> {
        self.roster.rename(id, name).await?;
        self.changed.tell();
        Ok(())
    }

    /// A device is off the roster now, and has nothing more to do here.
    pub(super) fn revoked(&self, id: EndpointId) {
        self.open.close(id);
        self.changed.tell();
    }

    async fn pair(&self, connection: Connection) {
        let id = connection.remote_id();
        let (request, asking) = match pairing::receive(connection).await {
            Ok(asked) => asked,
            Err(error) => return debug!(%id, %error, "a device that came to pair didn't ask"),
        };
        let answer = self.decide(id, &request).await;
        if let Err(error) = asking.answer(&answer).await {
            debug!(%id, %error, "a device that came to pair left before its answer");
        }
    }

    /// Adds the device to the roster if it holds an invitation.
    pub(super) async fn decide(&self, id: EndpointId, request: &Request) -> Answer {
        let paired = || Answer::Paired {
            host: self.name.clone(),
        };
        let claim = match self.invitations.claim(&request.secret, id) {
            Ok(Claimed::Now(claim)) => claim,
            Ok(Claimed::Before) if self.roster.device(id).is_some() => return paired(),
            // Revoked since, and an old link doesn't bring it back.
            Ok(Claimed::Before) => return Answer::Refused(Refusal::Used),
            Err(refusal) => return Answer::Refused(refusal),
        };
        match self.roster.add(id, &request.name, request.platform).await {
            Ok(device) => {
                claim.use_up(device);
                self.changed.tell();
                paired()
            }
            Err(ChangeError::InvalidName) => Answer::Refused(Refusal::Name),
            Err(error) => {
                warn!(%id, %error, "a device couldn't pair");
                Answer::Refused(Refusal::Failed)
            }
        }
    }
}
