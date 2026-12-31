//! The discovery service: a server that keeps a signed record for each key. It is upstream's `iroh-dns-server`, of which
//! link uses the two HTTP requests of <https://pkarr.org/relays>.

use std::{error::Error, fmt::Display, iter::successors, time::Duration};

use iroh::{
    Endpoint,
    address_lookup::{PkarrError, PkarrRelayClient},
};
use tokio::time::{sleep, timeout};
use url::Url;

use super::{Place, Word};

/// How long the service may take to answer.
const PATIENCE: Duration = Duration::from_secs(10);

/// The service takes a few records from one network at once, and then one every 4 seconds. So a person who asks for one code
/// after another has to wait a little, and doesn't have to be told.
const WAIT: Duration = Duration::from_secs(4);
const MOST_WAITS: u32 = 3;

/// The HTTP statuses that say more than that something is wrong.
const NOT_FOUND: u16 = 404;
const TOO_MANY_REQUESTS: u16 = 429;

type BoxError = Box<dyn Error + Send + Sync>;

/// The discovery service an app has chosen, as one of its devices reaches it.
#[derive(Debug, Clone)]
pub(crate) struct Service(PkarrRelayClient);

/// The service couldn't be reached, or gave no useful answer.
#[derive(Debug, thiserror::Error)]
#[error(transparent)]
pub(crate) struct ServiceError(#[from] pub(crate) BoxError);

impl Service {
    /// The service at `address`, a web address. `None` when it is none.
    pub(crate) fn at(address: &str, endpoint: &Endpoint) -> Option<Self> {
        let mut records = Url::parse(address).ok()?;
        let usable = matches!(records.scheme(), "https" | "http")
            && records.query().is_none()
            && records.fragment().is_none();
        if !usable {
            return None;
        }
        records
            .path_segments_mut()
            .ok()?
            .pop_if_empty()
            .push("pkarr");
        let resolver = endpoint.dns_resolver().ok()?.clone();
        let tls = endpoint.tls_config().clone();
        Some(Self(PkarrRelayClient::new(records, tls, resolver)))
    }

    /// The word at a place. `Some(None)` is a record that is no word.
    pub(crate) async fn look(&self, place: &Place) -> Result<Option<Option<Word>>, ServiceError> {
        match timeout(PATIENCE, self.0.resolve(place.key())).await {
            Ok(Ok(record)) => Ok(Some(Word::read(&record))),
            Ok(Err(error)) => match status_in(&error) {
                Some(NOT_FOUND) => Ok(None),
                status => Err(failed(&error, status)),
            },
            Err(elapsed) => Err(ServiceError(elapsed.into())),
        }
    }

    /// Leaves word at a place. The service says the same when it goes on keeping someone else's, so look there afterwards.
    pub(crate) async fn leave(&self, place: &Place, word: &Word) -> Result<(), ServiceError> {
        let record = place
            .sign(word)
            .map_err(|error| ServiceError(error.into()))?;
        let mut waits = MOST_WAITS;
        loop {
            match timeout(PATIENCE, self.0.publish(&record)).await {
                Ok(Ok(())) => return Ok(()),
                Ok(Err(error)) => match status_in(&error) {
                    Some(TOO_MANY_REQUESTS) if waits > 0 => {
                        waits -= 1;
                        sleep(WAIT).await;
                    }
                    status => return Err(failed(&error, status)),
                },
                Err(elapsed) => return Err(ServiceError(elapsed.into())),
            }
        }
    }
}

/// What the service answered, if that is the error.
fn status_in(error: &(dyn Error + 'static)) -> Option<u16> {
    successors(Some(error), |&error| error.source()).find_map(|error| {
        match error.downcast_ref::<PkarrError>()? {
            PkarrError::HttpRequest { status, .. } => Some(status.as_u16()),
            _ => None,
        }
    })
}

fn failed(error: &impl Display, status: Option<u16>) -> ServiceError {
    let why = match status {
        Some(status) => format!("it answered {status}"),
        // iroh's errors tell their reasons only in this form.
        None => format!("{error:#}"),
    };
    ServiceError(why.into())
}
