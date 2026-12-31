//! A host that a person has found by its short code, before they have said whether to join it.

use std::{error::Error, fmt, sync::Weak};

use iroh::{Endpoint, EndpointAddr};
use tokio::{sync::Mutex, time::timeout};

use super::{JoinedHost, PairError, REACH, joined_hosts::WeakJoinedHosts, presence::Presences};
use crate::{
    discovery::{Place, Service, ServiceError, Word},
    name,
    pairing::{
        AskError, Refusal, ShortCode,
        by_code::{self, Meeting, Wish},
    },
    roster::Platform,
};

/// The host that shows a short code, from [`Client::find`](super::Client::find). It has proved that it has the code, so its
/// name is its own. Nothing is joined yet: show the person the [name](Self::name), and [join](Self::join) on their yes.
///
/// Dropping it is their no. The code then stays good.
pub struct FoundHost {
    name: String,
    /// This device's own name.
    device: String,
    meeting: Mutex<Meeting>,
    /// Weak, since the app may keep it for longer than the client.
    hosts: WeakJoinedHosts,
    presences: Weak<Presences>,
}

/// Why no host was found by a short code.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum FindError {
    /// The client was started without a discovery service.
    #[error("no discovery service is set")]
    NoDiscovery,
    /// The discovery service didn't answer, or not as one does.
    #[error("the discovery service can't be reached: {0}")]
    DiscoveryUnreachable(#[source] Box<dyn Error + Send + Sync>),
    /// No host shows a code that begins like this one, or this device's clock is off by an hour or more.
    #[error("no host shows this code")]
    NotFound,
    /// A host shows a code that begins like this one, and then differs.
    #[error("the host shows another code")]
    Wrong,
    /// Wrong codes were tried too often, so the host needs a new one. Its link still works.
    #[error("this code was tried too often")]
    Void,
    /// Another device has paired with this code, or with its link.
    #[error("this invitation has already been used")]
    Used,
    /// The code wasn't used in time.
    #[error("this invitation has expired")]
    Expired,
    /// The host didn't answer in time, or the connection was lost before it did. It may be gone, and its code with it.
    #[error("the host can't be reached: {0}")]
    Unreachable(#[source] Box<dyn Error + Send + Sync>),
    /// The host's answer makes no sense to this version of link.
    #[error("the host gave an answer that this version doesn't understand")]
    NotUnderstood,
}

impl From<ServiceError> for FindError {
    fn from(error: ServiceError) -> Self {
        Self::DiscoveryUnreachable(error.0)
    }
}

impl From<AskError> for FindError {
    fn from(error: AskError) -> Self {
        match error {
            AskError::Refused(Refusal::Wrong) => Self::Wrong,
            AskError::Refused(Refusal::Void) => Self::Void,
            AskError::Refused(Refusal::Used) => Self::Used,
            // The host has cancelled it, or is just stopping.
            AskError::Refused(Refusal::Expired | Refusal::Unknown) => Self::Expired,
            AskError::Lost(error) => Self::Unreachable(error),
            AskError::Refused(_) | AskError::NotUnderstood => Self::NotUnderstood,
        }
    }
}

impl fmt::Debug for FoundHost {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FoundHost")
            .field("name", &self.name)
            .finish_non_exhaustive()
    }
}

/// Finds the host that shows `code`, and proves the code to it and it to this device.
pub(super) async fn find(
    endpoint: &Endpoint,
    service: &Service,
    code: &ShortCode,
) -> Result<(Meeting, String), FindError> {
    let [now, before, after] = Place::around_now(code.place());
    let (now, before, after) = tokio::try_join!(
        service.look(&now),
        service.look(&before),
        service.look(&after)
    )?;
    let mut why = FindError::NotFound;
    // Usually one. Another host's code of an hour ago may begin with the same digits, though, and anyone can leave word.
    for word in [now, before, after].into_iter().flatten().flatten() {
        match meet(endpoint, word, code).await {
            Ok(met) => return Ok(met),
            // Says less than what a host answered.
            Err(FindError::Unreachable(_)) if !matches!(why, FindError::NotFound) => {}
            Err(error) => why = error,
        }
    }
    Err(why)
}

async fn meet(
    endpoint: &Endpoint,
    word: Word,
    code: &ShortCode,
) -> Result<(Meeting, String), FindError> {
    let host = EndpointAddr::new(word.id).with_relay_url(word.relay);
    let connection = timeout(REACH, endpoint.connect(host, by_code::ALPN))
        .await
        .map_err(|elapsed| FindError::Unreachable(elapsed.into()))?
        .map_err(|error| FindError::Unreachable(error.into()))?;
    let (meeting, name) = by_code::prove(connection, endpoint.id(), code).await?;
    // It goes to screens and terminals, and comes from outside.
    let name = name::showable(&name).ok_or(FindError::NotUnderstood)?;
    Ok((meeting, name))
}

impl FoundHost {
    pub(super) fn new(
        (meeting, name): (Meeting, String),
        device: String,
        hosts: WeakJoinedHosts,
        presences: Weak<Presences>,
    ) -> Self {
        Self {
            name,
            device,
            meeting: Mutex::new(meeting),
            hosts,
            presences,
        }
    }

    /// The host's name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Joins the host. Call it on the person's yes, and not later than the code lasts.
    ///
    /// After [`HostFailed`](PairError::HostFailed) and [`NotSaved`](PairError::NotSaved) it can be called again. After any
    /// other error, find the host anew.
    pub async fn join(&self) -> Result<JoinedHost, PairError> {
        let wish = Wish {
            name: self.device.clone(),
            platform: Platform::current(),
        };
        let address = self.meeting.lock().await.join(wish).await?;
        let gone = || PairError::Unreachable("the client has stopped".into());
        let hosts = self.hosts.upgrade().ok_or_else(gone)?;
        let presences = self.presences.upgrade().ok_or_else(gone)?;
        let host = JoinedHost::new(self.name.clone(), address);
        hosts
            .add(host.clone())
            .await
            .map_err(|error| PairError::NotSaved(error.into()))?;
        presences.follow(host.id);
        Ok(host)
    }
}
