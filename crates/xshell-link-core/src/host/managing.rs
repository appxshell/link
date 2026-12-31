//! The host's side of the management protocol: does what a paired device asks, when the host's policy lets it.

use std::{error::Error, sync::Arc, time::Duration};

use iroh::endpoint::{Connection, RecvStream, SendStream};
use serde::de::IgnoredAny;
use tokio::{task::JoinSet, time::timeout};
use tracing::{debug, warn};

use super::door::Door;
use crate::{
    connection::{Lines, say},
    manage::{Answer, Ask, Listed, Refusal},
    roster::ChangeError,
};

/// How long a device that revoked itself may take to read the answer, before its connections end.
const FAREWELL: Duration = Duration::from_secs(2);

type BoxError = Box<dyn Error + Send + Sync>;

impl Door {
    /// Does what a device asks on its connection, until that ends.
    pub(super) async fn manage(self: &Arc<Self>, connection: &Connection) {
        let id = connection.remote_id();
        let mut asked = JoinSet::new();
        while let Ok(stream) = connection.accept_bi().await {
            let (door, connection) = (Arc::clone(self), connection.clone());
            asked.spawn(async move {
                if let Err(error) = door.obey(&connection, stream).await {
                    debug!(%id, %error, "a device that manages the host left before it was answered");
                }
            });
            // Lets go of those that are done.
            while asked.try_join_next().is_some() {}
        }
        // Not cut off: a change may be half done. None waits for the device any more.
        while asked.join_next().await.is_some() {}
    }

    async fn obey(
        &self,
        connection: &Connection,
        (mut send, receive): (SendStream, RecvStream),
    ) -> Result<(), BoxError> {
        let id = connection.remote_id();
        let mut lines = Lines::new(receive);
        let ask = match lines.next::<Ask>().await {
            Ok(Some(ask)) => ask,
            Ok(None) => return Ok(()),
            // From a newer version, which may ask for more.
            Err(error) if error.is::<serde_json::Error>() => {
                return say(&mut send, &Answer::Refused(Refusal::NotUnderstood)).await;
            }
            Err(error) => return Err(error),
        };
        let Some(device) = self.roster.device(id) else {
            // Revoked just now. Its connection is about to be closed for that, which is the answer.
            return Err(connection.closed().await.into());
        };
        if !self.management.lets(&device, &ask.request()) {
            return say(&mut send, &Answer::Refused(Refusal::NotAllowed)).await;
        }
        match ask {
            Ask::Devices => {
                for device in self.roster.devices() {
                    let presence = self.presences.of(device.id);
                    say(&mut send, &Answer::Device(Listed::new(device, presence))).await?;
                }
                Ok(())
            }
            Ask::Rename { device, name } => {
                let answer = match self.rename(device, &name).await {
                    Ok(()) => Answer::Renamed,
                    Err(error) => refused(&error),
                };
                say(&mut send, &answer).await
            }
            Ask::Revoke { device } => {
                let revoked = match self.roster.remove(device).await {
                    Ok(revoked) => Answer::Revoked(revoked),
                    Err(error) => return say(&mut send, &refused(&error)).await,
                };
                if device != id {
                    self.revoked(device);
                    return say(&mut send, &revoked).await;
                }
                // The answer goes first: with the connection it would be lost. The device closes the stream once it has it.
                let farewell = async {
                    say(&mut send, &revoked).await?;
                    lines.next::<IgnoredAny>().await
                };
                let told = timeout(FAREWELL, farewell).await;
                self.revoked(device);
                told?.map(drop)
            }
        }
    }
}

fn refused(error: &ChangeError) -> Answer {
    if let ChangeError::NotSaved(_) = error {
        warn!(%error, "what a device asked for couldn't be done");
    }
    Answer::Refused(Refusal::from(error))
}
