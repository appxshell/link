//! The management protocol, `xshell/link/manage/1`: a paired device lists the devices of its host, invites another, renames
//! and revokes. Who may, the host's [`Management`] says.
//!
//! The messages are in `docs/reference/manage.md`. One line of JSON each: a request on a stream of its own, and what the
//! host says to it. The host's side is in `host/managing.rs`, the device's in `client/managing.rs`.

use std::{fmt, sync::Arc, time::Duration};

use iroh::EndpointId;
use serde::{Deserialize, Serialize};

use crate::{
    connection::Path,
    control::DevicePresence,
    pairing::{CodeError, Offered},
    roster::{ChangeError, Device},
};

pub(crate) const ALPN: &[u8] = b"xshell/link/manage/1";

/// Which paired devices may manage a host: list its devices, invite, rename and revoke.
#[derive(Clone, Default)]
pub enum Management {
    /// All of them. A person can then revoke a lost phone from any other device, and whoever holds an unlocked one can
    /// too.
    #[default]
    Everyone,
    /// None: only the host's own program does.
    Nobody,
    /// Those that this function lets, asked before each request. It is called on a runtime's thread, so it shouldn't wait
    /// for anything.
    #[expect(clippy::type_complexity, reason = "a name for it would only hide it")]
    Ask(Arc<dyn Fn(&Device, &ManagementRequest) -> bool + Send + Sync>),
}

/// What a device wants to do to a host's devices.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ManagementRequest {
    /// See the list of them, and which are online.
    List,
    /// Invite another.
    Invite,
    /// Change the name that this one is shown by.
    Rename(EndpointId),
    /// Take this one off the list. It may be the one that asks.
    Revoke(EndpointId),
}

impl Management {
    pub(crate) fn lets(&self, device: &Device, request: &ManagementRequest) -> bool {
        match self {
            Self::Everyone => true,
            Self::Nobody => false,
            Self::Ask(rule) => rule(device, request),
        }
    }
}

impl fmt::Debug for Management {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Everyone => "Everyone",
            Self::Nobody => "Nobody",
            Self::Ask(_) => "Ask(..)",
        })
    }
}

/// A device's first line on a stream.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Ask {
    Devices,
    Invite { seconds: u64, code: bool },
    Rename { device: EndpointId, name: String },
    Revoke { device: EndpointId },
}

impl Ask {
    pub(crate) fn request(&self) -> ManagementRequest {
        match self {
            Self::Devices => ManagementRequest::List,
            Self::Invite { .. } => ManagementRequest::Invite,
            Self::Rename { device, .. } => ManagementRequest::Rename(*device),
            Self::Revoke { device } => ManagementRequest::Revoke(*device),
        }
    }
}

/// What a device says after it has asked for an invitation.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Later {
    Cancel,
}

/// A line of the host's.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Answer {
    /// One of its devices. The end of the stream is the end of the list.
    Device(Listed),
    Renamed,
    Revoked(Device),
    /// The invitation. What becomes of it follows, until the end of the stream says that it is over.
    Invited(Offered),
    CodeVoided,
    Paired(Device),
    Refused(Refusal),
}

/// A device as a line has it.
#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct Listed {
    #[serde(flatten)]
    pub(crate) device: Device,
    /// `None` when it is offline.
    online: Option<Online>,
}

#[derive(Debug, Serialize, Deserialize)]
struct Online {
    path: Path,
    /// In milliseconds.
    round_trip: u64,
}

impl Listed {
    pub(crate) fn new(device: Device, presence: DevicePresence) -> Self {
        let online = match presence {
            DevicePresence::Offline => None,
            DevicePresence::Online { path, round_trip } => Some(Online {
                path,
                round_trip: round_trip.as_millis() as u64,
            }),
        };
        Self { device, online }
    }

    pub(crate) fn presence(&self) -> DevicePresence {
        match &self.online {
            None => DevicePresence::Offline,
            Some(Online { path, round_trip }) => DevicePresence::Online {
                path: *path,
                round_trip: Duration::from_millis(*round_trip),
            },
        }
    }
}

/// Why the host didn't do it. Nothing has changed then.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Refusal {
    NotAllowed,
    UnknownDevice,
    InvalidName,
    NoDiscovery,
    NoRelay,
    DiscoveryUnreachable,
    NoFreePlace,
    /// The host couldn't, for a reason that its log has.
    Failed,
    /// The host doesn't know what was asked, or this device doesn't know the reason.
    #[serde(other)]
    NotUnderstood,
}

impl From<&ChangeError> for Refusal {
    fn from(error: &ChangeError) -> Self {
        match error {
            ChangeError::UnknownDevice(_) => Self::UnknownDevice,
            ChangeError::InvalidName => Self::InvalidName,
            ChangeError::NotSaved(_) => Self::Failed,
        }
    }
}

impl From<&CodeError> for Refusal {
    fn from(error: &CodeError) -> Self {
        match error {
            CodeError::NoDiscovery => Self::NoDiscovery,
            CodeError::NoRelay => Self::NoRelay,
            CodeError::DiscoveryUnreachable(_) => Self::DiscoveryUnreachable,
            CodeError::NoFreePlace => Self::NoFreePlace,
            CodeError::Network(_) => Self::Failed,
        }
    }
}
