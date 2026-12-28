//! One request on a stream of its own: bytes there and bytes back.

use std::error::Error;

use iroh::{
    EndpointId,
    endpoint::{ReadToEndError, RecvStream, SendStream, WriteError},
};

use super::StreamError;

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

impl From<StreamError> for RequestError {
    fn from(error: StreamError) -> Self {
        match error {
            StreamError::UnknownHost(id) => Self::UnknownHost(id),
            StreamError::Unreachable(error) => Self::Unreachable(error),
            StreamError::NotPaired => Self::NotPaired,
            StreamError::Interrupted(error) => Self::Interrupted(error),
        }
    }
}

/// Sends `message` on a stream just opened and returns the answer.
pub(super) async fn ask(
    (mut send, mut receive): (SendStream, RecvStream),
    message: &[u8],
) -> Result<Vec<u8>, RequestError> {
    let sending = async {
        send.write_all(message).await?;
        send.finish()?;
        Ok::<_, WriteError>(())
    };
    // At once, for a host that answers while it still reads. One that answers without reading to the end makes sending
    // fail, and its answer counts all the same.
    let (_, answer) = tokio::join!(sending, receive.read_to_end(MAX_ANSWER));
    answer.map_err(|error| match error {
        ReadToEndError::TooLong => RequestError::AnswerTooLong,
        ReadToEndError::Read(error) => StreamError::from(error).into(),
    })
}
