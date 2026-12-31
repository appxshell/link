//! The device's side of the management protocol: what a client asks of the hosts it has joined.

use std::{error::Error, time::Duration};

use iroh::{
    EndpointId,
    endpoint::{Connection, SendStream},
};
use tokio::select;
use tokio_util::sync::CancellationToken;

use super::Client;
use crate::{
    connection::{Lines, StreamError, say},
    control::DevicePresence,
    manage::{self, Answer, Ask, Later, Refusal},
    name,
    pairing::{CodeError, Invitation, News},
    roster::Device,
};

/// Why a host didn't do what a device asked of it. Nothing has changed then, except after
/// [`StreamError::Interrupted`], when the host may have done it all the same.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum ManageError {
    /// The host gave no answer. An older one that can't be managed counts as unreachable.
    #[error(transparent)]
    NoAnswer(#[from] StreamError),
    /// The host doesn't let this device do that.
    #[error("the host doesn't let this device manage it")]
    NotAllowed,
    /// No device on the host's roster has this identity.
    #[error("the host has no such device")]
    UnknownDevice,
    /// The name is empty, too long, or has a control character.
    #[error(
        "a name has 1 to {} characters, none of them a control character",
        name::MAX
    )]
    InvalidName,
    /// The host has no short code to give.
    #[error("the host has no short code to give: {0}")]
    NoCode(#[source] CodeError),
    /// The host couldn't do it, and its log says why.
    #[error("the host couldn't do it")]
    HostFailed,
    /// The host and this device have versions of link that don't understand each other in this.
    #[error("the host gave an answer that this version doesn't understand")]
    NotUnderstood,
}

/// A device of a joined host, as that host sees it.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct HostDevice {
    /// What the host's roster has of it.
    pub device: Device,
    /// Whether it was there when the host was asked.
    pub presence: DevicePresence,
}

/// A request that a host has been sent.
struct Asked {
    connection: Connection,
    send: SendStream,
    lines: Lines,
}

impl Client {
    /// The devices that a joined host trusts, the one that paired first at the front, as they are now. This one is among
    /// them, with the identity [`id`](Self::id).
    pub async fn devices_of(&self, host: EndpointId) -> Result<Vec<HostDevice>, ManageError> {
        let mut asked = self.ask(host, &Ask::Devices).await?;
        let mut devices = Vec::new();
        while let Some(answer) = asked.next().await? {
            let Answer::Device(listed) = answer else {
                return Err(ManageError::NotUnderstood);
            };
            let presence = listed.presence();
            devices.push(HostDevice {
                device: showable(listed.device)?,
                presence,
            });
        }
        Ok(devices)
    }

    /// Has a joined host offer to pair one more device within `lifetime`, at most an hour; `with_code` gives the
    /// invitation a [short code](Invitation::code) too, and it then lasts 10 minutes at most.
    ///
    /// The host holds the invitation, so it stays good when this device goes offline or drops it. What
    /// [`paired`](Invitation::paired) and [`code_voided`](Invitation::code_voided) wait for is then no longer heard: they
    /// end as if it had ended unused, and [`devices_of`](Self::devices_of) tells more.
    pub async fn invite_to(
        &self,
        host: EndpointId,
        lifetime: Duration,
        with_code: bool,
    ) -> Result<Invitation, ManageError> {
        let ask = Ask::Invite {
            seconds: lifetime.as_secs(),
            code: with_code,
        };
        let mut asked = self.ask(host, &ask).await?;
        let Some(Answer::Invited(offered)) = asked.next().await? else {
            return Err(ManageError::NotUnderstood);
        };
        let cancelled = CancellationToken::new();
        let end = cancelled.clone();
        let (invitation, news) = Invitation::elsewhere(offered, move || end.cancel());
        tokio::spawn(asked.follow(news, cancelled));
        Ok(invitation)
    }

    /// Changes the name that a joined host shows a device by. Spaces around it are dropped.
    pub async fn rename_on(
        &self,
        host: EndpointId,
        device: EndpointId,
        name: &str,
    ) -> Result<(), ManageError> {
        // Here too, since a longer one wouldn't fit in a line.
        let name = name::showable(name).ok_or(ManageError::InvalidName)?;
        let mut asked = self.ask(host, &Ask::Rename { device, name }).await?;
        match asked.next().await? {
            Some(Answer::Renamed) => Ok(()),
            _ => Err(ManageError::NotUnderstood),
        }
    }

    /// Takes a device off the roster of a joined host, for good, and has its connections closed: to come back it has to
    /// pair again. Returns what the roster knew of it.
    ///
    /// The device may be this one. The host then is [`NotPaired`](crate::Presence::NotPaired) until it is
    /// [forgotten](Self::forget).
    pub async fn revoke_on(
        &self,
        host: EndpointId,
        device: EndpointId,
    ) -> Result<Device, ManageError> {
        let mut asked = self.ask(host, &Ask::Revoke { device }).await?;
        match asked.next().await? {
            Some(Answer::Revoked(device)) => showable(device),
            _ => Err(ManageError::NotUnderstood),
        }
    }

    async fn ask(&self, host: EndpointId, ask: &Ask) -> Result<Asked, ManageError> {
        let connection = self.shared(host, manage::ALPN).await?;
        let (mut send, receive) = connection.open_bi().await.map_err(StreamError::from)?;
        if let Err(error) = say(&mut send, ask).await {
            return Err(broken(&connection, error));
        }
        Ok(Asked {
            connection,
            send,
            lines: Lines::new(receive),
        })
    }
}

impl Asked {
    /// The host's next line; `None` when it has no more to say.
    async fn next(&mut self) -> Result<Option<Answer>, ManageError> {
        match self.lines.next().await {
            Ok(Some(Answer::Refused(refusal))) => Err(refusal.into()),
            Ok(answer) => Ok(answer),
            Err(error) => Err(broken(&self.connection, error)),
        }
    }

    /// Hands on what the host says of an invitation, until it is over or the program has let go of it.
    async fn follow(self, news: News, cancelled: CancellationToken) {
        let Self {
            connection: _connection,
            mut send,
            mut lines,
        } = self;
        let hear = async {
            loop {
                match lines.next().await {
                    Ok(Some(Answer::CodeVoided)) => news.code_voided(),
                    Ok(Some(Answer::Paired(device))) => {
                        // One whose name can't be shown is on the list all the same.
                        if let Ok(device) = showable(device) {
                            news.paired(device);
                        }
                    }
                    _ => return,
                }
            }
        };
        let talk = async {
            select! {
                biased;
                () = cancelled.cancelled() => {
                    // Fails only when the host is gone, and then `hear` ends too.
                    let _ = say(&mut send, &Later::Cancel).await;
                    news.unheard().await;
                }
                () = news.unheard() => {}
            }
        };
        select! {
            () = hear => {}
            () = talk => {}
        }
    }
}

/// Why the host's answer didn't come.
fn broken(connection: &Connection, error: Box<dyn Error + Send + Sync>) -> ManageError {
    if error.is::<serde_json::Error>() {
        return ManageError::NotUnderstood;
    }
    match connection.close_reason() {
        Some(reason) => StreamError::from(reason).into(),
        None => StreamError::Interrupted(error).into(),
    }
}

/// `device` with a name that can go to screens and terminals: it comes from outside.
fn showable(mut device: Device) -> Result<Device, ManageError> {
    device.name = name::showable(&device.name).ok_or(ManageError::NotUnderstood)?;
    Ok(device)
}

impl From<Refusal> for ManageError {
    fn from(refusal: Refusal) -> Self {
        match refusal {
            Refusal::NotAllowed => Self::NotAllowed,
            Refusal::UnknownDevice => Self::UnknownDevice,
            Refusal::InvalidName => Self::InvalidName,
            Refusal::NoDiscovery => Self::NoCode(CodeError::NoDiscovery),
            Refusal::NoRelay => Self::NoCode(CodeError::NoRelay),
            Refusal::DiscoveryUnreachable => Self::NoCode(CodeError::DiscoveryUnreachable(
                "the host's log says why".into(),
            )),
            Refusal::NoFreePlace => Self::NoCode(CodeError::NoFreePlace),
            Refusal::Failed => Self::HostFailed,
            Refusal::NotUnderstood => Self::NotUnderstood,
        }
    }
}
