//! The host's side of the management protocol: does what a paired device asks, when the host's policy lets it.

use std::{error::Error, pin::pin, sync::Arc, time::Duration};

use iroh::{
    EndpointId,
    endpoint::{Connection, RecvStream, SendStream},
};
use tokio::{select, task::JoinSet, time::timeout};
use tracing::{debug, warn};

use super::door::Door;
use crate::{
    connection::{Lines, say},
    manage::{Answer, Ask, Later, Listed, Refusal},
    pairing::Invitation,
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
            let door = Arc::clone(self);
            asked.spawn(async move {
                if let Err(error) = door.obey(id, stream).await {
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
        id: EndpointId,
        (mut send, receive): (SendStream, RecvStream),
    ) -> Result<(), BoxError> {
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
        // Revoked just now, or not let.
        let device = self.roster.device(id);
        if !device.is_some_and(|device| self.management.lets(&device, &ask.request())) {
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
                    lines.next::<Later>().await
                };
                let told = timeout(FAREWELL, farewell).await;
                self.revoked(device);
                told?.map(drop)
            }
            Ask::Invite { seconds, code } => {
                let lifetime = Duration::from_secs(seconds);
                let invitation = if code {
                    match self.inviter.invite_with_code(lifetime).await {
                        Ok(invitation) => invitation,
                        Err(error) => {
                            warn!(%error, "a device asked for a short code, and there is none");
                            let refusal = Refusal::from(&error);
                            return say(&mut send, &Answer::Refused(refusal)).await;
                        }
                    }
                } else {
                    self.inviter.invite(lifetime).await
                };
                tell_of(&invitation, send, lines).await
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

/// Hands an invitation to the device that asked for it, and tells what becomes of it until it is over or the device has
/// heard enough. Then it stays good all the same.
async fn tell_of(
    invitation: &Invitation,
    mut send: SendStream,
    mut lines: Lines,
) -> Result<(), BoxError> {
    say(&mut send, &Answer::Invited(invitation.offered())).await?;
    let mut telling = pin!(async {
        if invitation.code_voided().await {
            say(&mut send, &Answer::CodeVoided).await?;
        }
        if let Some(device) = invitation.paired().await {
            say(&mut send, &Answer::Paired(device)).await?;
        }
        Ok(())
    });
    let mut listening = pin!(async {
        while let Ok(Some(Later::Cancel)) = lines.next().await {
            invitation.cancel();
        }
    });
    select! {
        told = &mut telling => told,
        () = &mut listening => Ok(()),
    }
}
