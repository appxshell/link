//! The invitations a host has open. Each lets one device in, once, for as long as it lasts.

use std::{
    fmt,
    sync::{Arc, Mutex, MutexGuard, PoisonError, Weak},
    time::{Duration, Instant, SystemTime},
};

use iroh::EndpointId;
use tokio::{sync::watch, time::timeout_at};

use super::{protocol::Refusal, secret::Secret};
use crate::roster::Device;

/// The longest an invitation lasts: whoever sees the link can use it until then.
const MAX_LIFETIME: Duration = Duration::from_secs(60 * 60);

/// How long an invitation is remembered after its time, so that a late device hears why it can't pair.
const MEMORY: Duration = Duration::from_secs(60 * 60);

/// An offer to pair one device, made by [`Host::invite`](crate::Host::invite).
///
/// Dropping it changes nothing: the link stays good until a device uses it, it expires or the host stops.
pub struct Invitation {
    link: String,
    local_only: bool,
    secret: Secret,
    lasts: Lasts,
    state: watch::Receiver<State>,
    /// Weak, so that `paired` hears when the host is gone.
    invitations: Weak<Invitations>,
}

/// Leaves the link out, which would otherwise end up in logs.
impl fmt::Debug for Invitation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Invitation")
            .field("expires", &self.expires())
            .field("local_only", &self.local_only)
            .finish_non_exhaustive()
    }
}

/// All invitations of one host, until some time after they expired.
#[derive(Debug, Default)]
pub(crate) struct Invitations(Mutex<Vec<Entry>>);

#[derive(Debug)]
struct Entry {
    secret: Secret,
    lasts: Lasts,
    state: watch::Sender<State>,
}

#[derive(Debug, Clone)]
enum State {
    /// Nobody has used it.
    Open,
    /// A device has shown its secret, and the roster is being saved.
    Claimed,
    /// This device has paired with it.
    Used(Device),
}

/// When an invitation ends, by both clocks: one of them stops while the computer sleeps, and a person can set the other
/// back.
#[derive(Debug, Clone, Copy)]
struct Lasts {
    until: Instant,
    until_by_calendar: SystemTime,
}

impl Lasts {
    fn over(&self) -> bool {
        Instant::now() >= self.until || SystemTime::now() >= self.until_by_calendar
    }

    fn forgotten(&self) -> bool {
        Instant::now() >= self.until + MEMORY
    }
}

/// What a device gets for the right secret.
#[derive(Debug)]
pub(crate) enum Claimed {
    /// The invitation, for this device to use up.
    Now(Claim),
    /// Nothing new: it has already used this invitation up, and asks again because it missed the answer.
    Before,
}

/// An invitation in the hands of one device. Dropping it without [`use_up`](Self::use_up) opens the invitation again.
#[derive(Debug)]
pub(crate) struct Claim(watch::Sender<State>);

impl Invitations {
    /// Opens an invitation. `link` makes the text that hands its secret over.
    pub(crate) fn open(
        self: &Arc<Self>,
        lifetime: Duration,
        local_only: bool,
        link: impl FnOnce(Secret) -> String,
    ) -> Invitation {
        let lifetime = lifetime.min(MAX_LIFETIME);
        let secret = Secret::generate();
        let lasts = Lasts {
            until: Instant::now() + lifetime,
            until_by_calendar: SystemTime::now() + lifetime,
        };
        let (sender, state) = watch::channel(State::Open);
        let mut entries = self.lock();
        entries.retain(|entry| !entry.lasts.forgotten());
        entries.push(Entry {
            secret,
            lasts,
            state: sender,
        });
        drop(entries);
        Invitation {
            link: link(secret),
            local_only,
            secret,
            lasts,
            state,
            invitations: Arc::downgrade(self),
        }
    }

    /// Takes the invitation with this secret for `device`, or says why it can't have it.
    pub(crate) fn claim(&self, secret: &Secret, device: EndpointId) -> Result<Claimed, Refusal> {
        let entries = self.lock();
        let entry = entries
            .iter()
            .find(|entry| entry.secret.matches(secret))
            .ok_or(Refusal::Unknown)?;
        let state = entry.state.borrow().clone();
        match state {
            State::Used(by) if by.id == device => Ok(Claimed::Before),
            State::Used(_) | State::Claimed => Err(Refusal::Used),
            State::Open if entry.lasts.over() => Err(Refusal::Expired),
            State::Open => {
                entry.state.send_replace(State::Claimed);
                Ok(Claimed::Now(Claim(entry.state.clone())))
            }
        }
    }

    /// Ends all of them, for a host that stops.
    pub(crate) fn end(&self) {
        self.lock().clear();
    }

    fn lock(&self) -> MutexGuard<'_, Vec<Entry>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Claim {
    /// `device` is on the roster now, and the invitation is spent.
    pub(crate) fn use_up(self, device: Device) {
        self.0.send_replace(State::Used(device));
    }
}

impl Drop for Claim {
    fn drop(&mut self) {
        self.0.send_if_modified(|state| {
            let claimed = matches!(state, State::Claimed);
            if claimed {
                *state = State::Open;
            }
            claimed
        });
    }
}

impl Invitation {
    /// The pairing link, or the ticket alone when the host has no pairing page. Show it as a QR code and as text to
    /// copy. Whoever sees it first can use it, so keep it out of logs.
    pub fn link(&self) -> &str {
        &self.link
    }

    /// When it stops working.
    pub fn expires(&self) -> SystemTime {
        self.lasts.until_by_calendar
    }

    /// Whether the host was on no relay when it made the link, because it has none or reached none in time. The link then
    /// works only for a device that can reach the host directly, usually one on the same network.
    pub fn local_only(&self) -> bool {
        self.local_only
    }

    /// Waits until a device has paired with it, and returns that device; `None` when it expired or was cancelled.
    pub async fn paired(&self) -> Option<Device> {
        let mut state = self.state.clone();
        loop {
            let now = state.borrow_and_update().clone();
            // An error is the host letting go of the invitation: it was cancelled, or the host is gone.
            match now {
                State::Used(device) => return Some(device),
                // Its time doesn't count while a device is getting in.
                State::Claimed => state.changed().await.ok()?,
                State::Open => timeout_at(self.lasts.until.into(), state.changed())
                    .await
                    .ok()?
                    .ok()?,
            }
        }
    }

    /// Ends it now. A device whose pairing has already begun still gets in.
    pub fn cancel(self) {
        let Some(invitations) = self.invitations.upgrade() else {
            return;
        };
        // A used one stays, for a device that missed the answer.
        invitations.lock().retain(|entry| {
            !entry.secret.matches(&self.secret) || matches!(*entry.state.borrow(), State::Used(_))
        });
    }
}
