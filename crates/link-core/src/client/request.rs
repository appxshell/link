//! One request over a connection of its own: bytes there and bytes back.

use std::error::Error;

use iroh::{
    EndpointId,
    endpoint::{Connection, ReadToEndError},
};

use crate::connection::{DONE, turned_away};

/// The longest answer that is read, in bytes. It is held in memory whole.
const MAX_ANSWER: usize = 16 * 1024 * 1024;

/// Why a request has no answer.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum RequestError {
    /// This device hasn't joined a host with this identity.
    #[error("no joined host has the identity {0}")]
    UnknownHost(EndpointId),
    /// No connection could be made in time, so the message wasn't sent.
    #[error("the host can't be reached: {0}")]
    Unreachable(#[source] Box<dyn Error + Send + Sync>),
    /// The host doesn't trust this device any more. It has to pair again.
    #[error("the host doesn't trust this device any more")]
    NotPaired,
    /// The connection or the stream ended before the whole answer arrived. The host may have acted on the message.
    #[error("the connection ended before the answer was complete: {0}")]
    Interrupted(#[source] Box<dyn Error + Send + Sync>),
    /// The answer is over 16 MiB.
    #[error("the answer is longer than {MAX_ANSWER} bytes")]
    AnswerTooLong,
}

/// Sends `message` and returns the answer. Closes the connection.
pub(super) async fn ask(connection: &Connection, message: &[u8]) -> Result<Vec<u8>, RequestError> {
    let answer = exchange(connection, message).await;
    let not_paired = turned_away(connection);
    connection.close(DONE, b"done");
    match answer {
        Err(RequestError::Interrupted(_)) if not_paired => Err(RequestError::NotPaired),
        answer => answer,
    }
}

async fn exchange(connection: &Connection, message: &[u8]) -> Result<Vec<u8>, RequestError> {
    let (mut send, mut receive) = connection
        .open_bi()
        .await
        .map_err(|error| RequestError::Interrupted(error.into()))?;
    let sending = async {
        send.write_all(message).await?;
        send.finish()?;
        Ok::<_, Box<dyn Error + Send + Sync>>(())
    };
    // At once, for a host that answers while it still reads. One that answers without reading to the end makes sending
    // fail, and its answer counts all the same.
    let (_, answer) = tokio::join!(sending, receive.read_to_end(MAX_ANSWER));
    answer.map_err(|error| match error {
        ReadToEndError::TooLong => RequestError::AnswerTooLong,
        ReadToEndError::Read(error) => RequestError::Interrupted(error.into()),
    })
}
