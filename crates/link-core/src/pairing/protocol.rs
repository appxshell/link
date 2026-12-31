//! `xshell/link/pair/1`: one JSON object from the device, one back from the host.

use std::{error::Error, time::Duration};

use iroh::endpoint::{Connection, SendStream};
use serde::{Deserialize, Serialize};
use tokio::time::timeout;

use super::secret::Secret;
use crate::{connection::DONE, roster::Platform};

pub(crate) const ALPN: &[u8] = b"xshell/link/pair/1";

/// The longest message, in bytes. Anyone can connect here, so the host reads no more than a request can need.
const MAX_MESSAGE: usize = 1024;

/// How long each side waits for the other.
pub(super) const PATIENCE: Duration = Duration::from_secs(10);

type BoxError = Box<dyn Error + Send + Sync>;

/// What a device says to pair. Who it is, its connection has proved.
#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct Request {
    pub(crate) secret: Secret,
    pub(crate) name: String,
    pub(crate) platform: Platform,
}

/// What the host says back.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Answer {
    /// The device is on the roster of the host with this name.
    Paired { host: String },
    /// It isn't.
    Refused(Refusal),
}

/// Why a host doesn't let a device pair.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Refusal {
    /// Another device has used the invitation, or this one has and was revoked since.
    Used,
    /// The invitation's time was up.
    Expired,
    /// The host has no such invitation.
    Unknown,
    /// The device's name breaks the rules.
    Name,
    /// The host couldn't save its roster.
    Failed,
    /// The short code isn't this one.
    Wrong,
    /// The short code was tried too often.
    Void,
    /// A reason that this version doesn't know.
    #[serde(other)]
    Other,
}

/// The host's side of a pairing that has asked and waits for its answer.
#[derive(Debug)]
pub(crate) struct Asking {
    connection: Connection,
    send: SendStream,
}

/// Waits for what a device that has just connected asks.
pub(crate) async fn receive(connection: Connection) -> Result<(Request, Asking), BoxError> {
    timeout(PATIENCE, async {
        let (send, mut receive) = connection.accept_bi().await?;
        let request = serde_json::from_slice(&receive.read_to_end(MAX_MESSAGE).await?)?;
        Ok((request, Asking { connection, send }))
    })
    .await?
}

impl Asking {
    /// Answers, and waits until the device has read it.
    pub(crate) async fn answer(mut self, answer: &Answer) -> Result<(), BoxError> {
        timeout(PATIENCE, async {
            self.send.write_all(&serde_json::to_vec(answer)?).await?;
            self.send.finish()?;
            // Dropping the connection sooner could overtake the answer.
            self.connection.closed().await;
            Ok(())
        })
        .await?
    }
}

/// The device's side: asks over a connection to the host, which it closes, and returns the name of the host it has paired
/// with.
pub(crate) async fn ask(connection: &Connection, request: &Request) -> Result<String, AskError> {
    let answer = timeout(PATIENCE, async {
        let lost = |error: BoxError| AskError::Lost(error);
        let (mut send, mut receive) = connection.open_bi().await.map_err(|e| lost(e.into()))?;
        let request = serde_json::to_vec(request).map_err(|e| lost(e.into()))?;
        send.write_all(&request).await.map_err(|e| lost(e.into()))?;
        send.finish().map_err(|e| lost(e.into()))?;
        let answer = receive
            .read_to_end(MAX_MESSAGE)
            .await
            .map_err(|e| lost(e.into()))?;
        match serde_json::from_slice(&answer) {
            Ok(Answer::Paired { host }) => Ok(host),
            Ok(Answer::Refused(refusal)) => Err(AskError::Refused(refusal)),
            Err(_) => Err(AskError::NotUnderstood),
        }
    })
    .await
    .unwrap_or_else(|elapsed| Err(AskError::Lost(elapsed.into())));
    connection.close(DONE, b"done");
    answer
}

/// Why a device hasn't paired.
#[derive(Debug)]
pub(crate) enum AskError {
    /// The host doesn't let it.
    Refused(Refusal),
    /// The host said nothing in time, or the connection broke.
    Lost(BoxError),
    /// It said something else.
    NotUnderstood,
}
