//! The way in by short code: a second endpoint, open for as long as one code lasts.

use std::{pin::pin, sync::Arc, time::Duration};

use iroh::{
    Endpoint, RelayMode, RelayUrl,
    endpoint::{Connection, Incoming},
};
use tokio::{select, task::JoinSet, time::timeout};
use tokio_util::sync::CancellationToken;
use tracing::debug;

use super::door::{Door, HANDSHAKE};
use crate::{
    connection::{INVITATION_OVER, open_code_endpoint},
    discovery::{Place, Service, ServiceError, Word},
    pairing::{
        Answer, CodeOffer, Request, ShortCode,
        by_code::{self, Wish},
    },
};

/// How long the endpoint may take to reach the relay that the host is on already.
const RELAY_PATIENCE: Duration = Duration::from_secs(10);

/// How many places are tried. With one in ten of them taken, all these are once in a hundred million times.
const MOST_PLACES: usize = 8;

/// Why a host has no short code to give. A pairing link works all the same.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum CodeError {
    /// The host was started without a discovery service.
    #[error("no discovery service is set")]
    NoDiscovery,
    /// The host is on no relay, because it has none or reaches none now.
    #[error("the host is on no relay")]
    NoRelay,
    /// The discovery service didn't answer, or not as one does.
    #[error("the discovery service can't be reached: {0}")]
    DiscoveryUnreachable(#[source] Box<dyn std::error::Error + Send + Sync>),
    /// The places that were tried all belong to other hosts now, or somebody is taking them. Try again in an hour at the
    /// latest.
    #[error("the discovery service has no free place now")]
    NoFreePlace,
    /// The system gave no endpoint.
    #[error("the network can't be used: {0}")]
    Network(#[source] Box<dyn std::error::Error + Send + Sync>),
}

impl From<ServiceError> for CodeError {
    fn from(error: ServiceError) -> Self {
        Self::DiscoveryUnreachable(error.0)
    }
}

/// An endpoint that devices find by a short code.
#[derive(Debug)]
pub(super) struct CodeEndpoint(Endpoint);

/// It, once its code belongs to an invitation.
#[derive(Debug)]
pub(super) struct CodeDoor {
    endpoint: Endpoint,
    offer: CodeOffer,
}

impl CodeEndpoint {
    /// Opens one on `relays` and leaves word of it, at a place that nobody has.
    pub(super) async fn open(
        relays: RelayMode,
        service: &Service,
    ) -> Result<(Self, ShortCode), CodeError> {
        let endpoint = open_code_endpoint(relays, vec![by_code::ALPN.to_vec()])
            .await
            .map_err(|error| CodeError::Network(error.into()))?;
        timeout(RELAY_PATIENCE, endpoint.online())
            .await
            .map_err(|_| CodeError::NoRelay)?;
        let relay = relay_of(&endpoint).ok_or(CodeError::NoRelay)?;
        let word = Word {
            id: endpoint.id(),
            relay,
        };
        let code = leave_word(service, &word).await?;
        Ok((Self(endpoint), code))
    }

    pub(super) fn open_for(self, offer: CodeOffer) -> CodeDoor {
        CodeDoor {
            endpoint: self.0,
            offer,
        }
    }
}

/// The relay an endpoint is on, if it is on one.
pub(super) fn relay_of(endpoint: &Endpoint) -> Option<RelayUrl> {
    endpoint.addr().relay_urls().next().cloned()
}

/// Leaves word at a free place, and returns the code that leads there.
async fn leave_word(service: &Service, word: &Word) -> Result<ShortCode, CodeError> {
    for _ in 0..MOST_PLACES {
        let code = ShortCode::draw();
        let places = Place::around_now(code.place());
        let [now, before, after] = &places;
        // A device looks in all three.
        let (one, two, three) =
            tokio::try_join!(service.look(now), service.look(before), service.look(after))?;
        if one.or(two).or(three).is_some() {
            continue;
        }
        service.leave(now, word).await?;
        // Somebody may have been quicker, or has dated a record ahead, which the service then keeps.
        if service.look(now).await?.flatten().as_ref() == Some(word) {
            return Ok(code);
        }
    }
    Err(CodeError::NoFreePlace)
}

impl CodeDoor {
    /// Lets in who has the code, until the invitation has ended or the host stops.
    pub(super) async fn keep(self, host: Arc<Door>) {
        let door = Arc::new(self);
        let over = CancellationToken::new();
        let mut visitors = JoinSet::new();
        {
            let mut ended = pin!(door.offer.over());
            loop {
                select! {
                    () = &mut ended => break,
                    incoming = door.endpoint.accept() => match incoming {
                        Some(incoming) => {
                            let (door, host, over) = (Arc::clone(&door), Arc::clone(&host), over.clone());
                            visitors.spawn(async move { door.answer(incoming, &host, &over).await });
                        }
                        None => break,
                    },
                    // Lets go of those that have left.
                    Some(_) = visitors.join_next() => {}
                }
            }
        }
        over.cancel();
        // Not cut off: one of them may be a device whose pairing is being saved.
        while visitors.join_next().await.is_some() {}
        door.endpoint.close().await;
    }

    async fn answer(&self, incoming: Incoming, host: &Door, over: &CancellationToken) {
        let connection = match timeout(HANDSHAKE, async { incoming.await }).await {
            Ok(Ok(connection)) => connection,
            Ok(Err(error)) => return debug!(%error, "a connection failed before it was made"),
            Err(_) => return debug!("a connection took too long to be made"),
        };
        if let Err(error) = self.let_in(connection, host, over).await {
            debug!(%error, "a device that came with a short code left");
        }
    }

    async fn let_in(
        &self,
        connection: Connection,
        host: &Door,
        over: &CancellationToken,
    ) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let id = connection.remote_id();
        let end = {
            let connection = connection.clone();
            async move {
                over.cancelled().await;
                connection.close(INVITATION_OVER, b"the invitation is over");
            }
        };
        let mut end = pin!(end);
        let proving = by_code::receive(connection, &self.offer, self.endpoint.id(), &host.name);
        let guest = select! {
            guest = proving => guest?,
            () = &mut end => return Ok(()),
        };
        // `None`: it was refused, and knows.
        let Some(mut guest) = guest else {
            return Ok(());
        };
        loop {
            // Until the person at the device has decided.
            let wish = select! {
                wish = guest.wish() => wish?,
                () = &mut end => return Ok(()),
            };
            let Some(Wish { name, platform }) = wish else {
                return Ok(());
            };
            let request = Request {
                secret: self.offer.secret(),
                name,
                platform,
            };
            match host.decide(id, &request).await {
                Answer::Paired { .. } => return guest.welcome(host.endpoint.addr()).await,
                Answer::Refused(refusal) => guest.refuse(refusal).await?,
            }
        }
    }
}
