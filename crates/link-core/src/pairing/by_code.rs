//! `xshell/link/code/1`: a device and a host prove to each other that they have the same short code, and then pair, on one
//! two-way stream that the device opens.

use std::{error::Error, time::Duration};

use iroh::{
    EndpointAddr, EndpointId,
    endpoint::{Connection, ConnectionError, SendStream},
};
use iroh_tickets::endpoint::EndpointTicket;
use serde::{Deserialize, Serialize};
use tokio::time::timeout;

use super::{
    CodeOffer, ShortCode,
    proof::{Opening, Proof, Sides},
    protocol::{AskError, PATIENCE, Refusal},
};
use crate::{
    connection::{DONE, INVITATION_OVER, Lines, say},
    roster::Platform,
};

pub(crate) const ALPN: &[u8] = b"xshell/link/code/1";

type BoxError = Box<dyn Error + Send + Sync>;

/// What a device says.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum FromDevice {
    Opening(Opening),
    Proof(Proof),
    /// The person has said yes.
    Join(Wish),
}

/// How a device wants to be on the roster.
#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct Wish {
    pub(crate) name: String,
    pub(crate) platform: Platform,
}

/// What a host says.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum FromHost {
    Opening(Opening),
    /// The device has the right code, and so has the host with this name.
    Proven {
        proof: Proof,
        host: String,
    },
    /// The device is on the roster of the host that is found here from now on.
    Paired {
        address: EndpointTicket,
    },
    Refused(Refusal),
}

/// A device that has proved the code, as its host sees it.
#[derive(Debug)]
pub(crate) struct Guest(Talk);

/// A host that has proved the code, as the device sees it.
#[derive(Debug)]
pub(crate) struct Meeting(Talk);

#[derive(Debug)]
struct Talk {
    connection: Connection,
    send: SendStream,
    lines: Lines,
}

/// The host's side: lets a device that has just connected prove the code to it, under the identity `host` made for that.
/// `None` when it was refused.
pub(crate) async fn receive(
    connection: Connection,
    offer: &CodeOffer,
    host: EndpointId,
    name: &str,
) -> Result<Option<Guest>, BoxError> {
    let device = connection.remote_id();
    timeout(PATIENCE, async {
        let (send, receive) = connection.accept_bi().await?;
        let mut talk = Talk {
            connection,
            send,
            lines: Lines::new(receive),
        };
        let Some(FromDevice::Opening(opening)) = talk.lines.next().await? else {
            return Err("it didn't begin".into());
        };
        let (begun, own) = Sides { device, host }.begin_as_host(offer.code());
        let proofs = begun.finish_as_host(&opening)?;
        talk.say(&FromHost::Opening(own)).await?;
        let Some(FromDevice::Proof(proof)) = talk.lines.next().await? else {
            return Err("it proved nothing".into());
        };
        let judged = offer
            .judge(proof == proofs.device)
            .and_then(|()| offer.open_to(device));
        if let Err(refusal) = judged {
            talk.say_last(&FromHost::Refused(refusal)).await?;
            return Ok(None);
        }
        let proven = FromHost::Proven {
            proof: proofs.host,
            host: name.to_owned(),
        };
        talk.say(&proven).await?;
        Ok(Some(Guest(talk)))
    })
    .await?
}

impl Guest {
    /// Waits for as long as the person takes to decide. `None` when the device has left.
    pub(crate) async fn wish(&mut self) -> Result<Option<Wish>, BoxError> {
        match self.0.lines.next().await? {
            Some(FromDevice::Join(wish)) => Ok(Some(wish)),
            Some(_) => Err("it said something else".into()),
            None => Ok(None),
        }
    }

    /// Tells a device that it is on the roster, and waits until it has read it.
    pub(crate) async fn welcome(mut self, host: EndpointAddr) -> Result<(), BoxError> {
        let paired = FromHost::Paired {
            address: host.into(),
        };
        timeout(PATIENCE, self.0.say_last(&paired)).await?
    }

    /// Tells it that it isn't. It can ask again.
    pub(crate) async fn refuse(&mut self, refusal: Refusal) -> Result<(), BoxError> {
        timeout(PATIENCE, self.0.say(&FromHost::Refused(refusal))).await?
    }
}

impl Talk {
    async fn say(&mut self, line: &impl Serialize) -> Result<(), BoxError> {
        say(&mut self.send, line).await
    }

    /// Says what the other side leaves after, and waits until it has. Dropping the connection sooner could overtake it.
    async fn say_last(&mut self, line: &FromHost) -> Result<(), BoxError> {
        self.say(line).await?;
        self.send.finish()?;
        self.connection.closed().await;
        Ok(())
    }

    /// What the host says next to a device.
    async fn hear(&mut self) -> Result<FromHost, AskError> {
        match self.lines.next().await {
            Ok(Some(FromHost::Refused(refusal))) => Err(AskError::Refused(refusal)),
            Ok(Some(said)) => Ok(said),
            Ok(None) => Err(self.lost("the host said nothing more".into())),
            Err(error) if error.is::<serde_json::Error>() => Err(AskError::NotUnderstood),
            Err(error) => Err(self.lost(error)),
        }
    }

    fn lost(&self, error: BoxError) -> AskError {
        match self.connection.close_reason() {
            Some(ConnectionError::ApplicationClosed(closed))
                if closed.error_code == INVITATION_OVER =>
            {
                AskError::Refused(Refusal::Expired)
            }
            _ => AskError::Lost(error),
        }
    }
}

/// The device's side: proves the code to whoever is at the other end of `connection`, and has them prove it. Returns the
/// host and its name.
pub(crate) async fn prove(
    connection: Connection,
    device: EndpointId,
    code: &ShortCode,
) -> Result<(Meeting, String), AskError> {
    let host = connection.remote_id();
    within(PATIENCE, async {
        let (send, receive) = connection.open_bi().await.map_err(|e| lost(e.into()))?;
        let mut talk = Talk {
            connection,
            send,
            lines: Lines::new(receive),
        };
        let (begun, own) = Sides { device, host }.begin_as_device(code);
        talk.say(&FromDevice::Opening(own)).await.map_err(lost)?;
        let FromHost::Opening(opening) = talk.hear().await? else {
            return Err(AskError::NotUnderstood);
        };
        let proofs = begun
            .finish_as_device(&opening)
            .map_err(|_| AskError::NotUnderstood)?;
        talk.say(&FromDevice::Proof(proofs.device))
            .await
            .map_err(lost)?;
        match talk.hear().await? {
            FromHost::Proven { proof, host } if proof == proofs.host => Ok((Meeting(talk), host)),
            // Someone who has only waited for this device to prove the code.
            FromHost::Proven { .. } => Err(AskError::Refused(Refusal::Wrong)),
            _ => Err(AskError::NotUnderstood),
        }
    })
    .await
}

impl Meeting {
    /// Asks to be put on the roster, and returns where the host is found from now on. After a refusal it can be asked
    /// again.
    pub(crate) async fn join(&mut self, wish: Wish) -> Result<EndpointAddr, AskError> {
        let talk = &mut self.0;
        within(PATIENCE, async {
            if let Err(error) = talk.say(&FromDevice::Join(wish)).await {
                return Err(talk.lost(error));
            }
            match talk.hear().await? {
                FromHost::Paired { address } => Ok(address.into()),
                _ => Err(AskError::NotUnderstood),
            }
        })
        .await
    }
}

/// The host waits for this to know that its last word was read.
impl Drop for Meeting {
    fn drop(&mut self) {
        self.0.connection.close(DONE, b"done");
    }
}

fn lost(error: BoxError) -> AskError {
    AskError::Lost(error)
}

async fn within<T>(
    limit: Duration,
    work: impl Future<Output = Result<T, AskError>>,
) -> Result<T, AskError> {
    timeout(limit, work)
        .await
        .unwrap_or_else(|elapsed| Err(AskError::Lost(elapsed.into())))
}
