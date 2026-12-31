//! The invitations a host has open. Each lets one device in, once, for as long as it lasts.

use std::{
    fmt,
    sync::{Arc, Mutex, MutexGuard, PoisonError, Weak},
    time::{Duration, Instant, SystemTime},
};

use iroh::EndpointId;
use tokio::{select, sync::watch, time::timeout_at};

use super::{ShortCode, protocol::Refusal, secret::Secret};
use crate::roster::Device;

/// The longest an invitation lasts: whoever sees the link can use it until then.
const MAX_LIFETIME: Duration = Duration::from_secs(60 * 60);

/// The longest an invitation with a short code lasts. A code is typed at once, and is easier to guess than a link.
pub(crate) const MAX_CODE_LIFETIME: Duration = Duration::from_secs(10 * 60);

/// How many wrong codes a host hears before the code is void.
const MOST_WRONG: u8 = 3;

/// How long an invitation is remembered after its time, so that a late device hears why it can't pair.
const MEMORY: Duration = Duration::from_secs(60 * 60);

/// An offer to pair one device, made by [`Host::invite`](crate::Host::invite) or
/// [`Host::invite_with_code`](crate::Host::invite_with_code).
///
/// Dropping it changes nothing: the link and the code stay good until a device uses it, it expires or the host stops.
pub struct Invitation {
    link: String,
    local_only: bool,
    secret: Secret,
    lasts: Lasts,
    state: watch::Receiver<State>,
    /// Weak, so that `paired` hears when the host is gone.
    invitations: Weak<Invitations>,
    code: Option<Code>,
}

/// An invitation's short code, for the person who reads it out.
struct Code {
    digits: String,
    wrong: watch::Receiver<u8>,
}

/// An invitation's short code, for the door that lets devices in by it.
#[derive(Debug)]
pub(crate) struct CodeOffer {
    code: ShortCode,
    /// How many wrong codes were tried.
    wrong: watch::Sender<u8>,
    secret: Secret,
    lasts: Lasts,
    state: watch::Receiver<State>,
    invitations: Weak<Invitations>,
}

/// Leaves the link out, which would otherwise end up in logs.
impl fmt::Debug for Invitation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Invitation")
            .field("expires", &self.expires())
            .field("local_only", &self.local_only)
            .field("has_code", &self.code.is_some())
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
            code: None,
        }
    }

    /// Takes the invitation with this secret for `device`, or says why it can't have it.
    pub(crate) fn claim(&self, secret: &Secret, device: EndpointId) -> Result<Claimed, Refusal> {
        let entries = self.lock();
        let entry = Self::find(&entries, secret)?;
        if entry.open_to(device)? {
            entry.state.send_replace(State::Claimed);
            Ok(Claimed::Now(Claim(entry.state.clone())))
        } else {
            Ok(Claimed::Before)
        }
    }

    fn find<'a>(entries: &'a [Entry], secret: &Secret) -> Result<&'a Entry, Refusal> {
        entries
            .iter()
            .find(|entry| entry.secret.matches(secret))
            .ok_or(Refusal::Unknown)
    }

    /// Ends all of them, for a host that stops.
    pub(crate) fn end(&self) {
        self.lock().clear();
    }

    fn lock(&self) -> MutexGuard<'_, Vec<Entry>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Entry {
    /// Whether `device` can use it up now; `false` when it has done so already. Or why it can't have it.
    fn open_to(&self, device: EndpointId) -> Result<bool, Refusal> {
        match &*self.state.borrow() {
            State::Used(by) if by.id == device => Ok(false),
            State::Used(_) | State::Claimed => Err(Refusal::Used),
            State::Open if self.lasts.over() => Err(Refusal::Expired),
            State::Open => Ok(true),
        }
    }
}

impl CodeOffer {
    pub(crate) fn code(&self) -> &ShortCode {
        &self.code
    }

    /// The secret of the invitation, for a device that has proved the code.
    pub(crate) fn secret(&self) -> Secret {
        self.secret
    }

    /// Counts a wrong code, and says whether the device may go on.
    pub(crate) fn judge(&self, right: bool) -> Result<(), Refusal> {
        let mut verdict = Ok(());
        // One at a time: a stranger may try many at once.
        self.wrong.send_if_modified(|wrong| {
            if *wrong >= MOST_WRONG {
                verdict = Err(Refusal::Void);
                return false;
            }
            if right {
                return false;
            }
            *wrong += 1;
            verdict = Err(if *wrong == MOST_WRONG {
                Refusal::Void
            } else {
                Refusal::Wrong
            });
            true
        });
        verdict
    }

    /// Whether this device could still use the invitation up, or why not.
    pub(crate) fn open_to(&self, device: EndpointId) -> Result<(), Refusal> {
        let invitations = self.invitations.upgrade().ok_or(Refusal::Unknown)?;
        let entries = invitations.lock();
        Invitations::find(&entries, &self.secret)?
            .open_to(device)
            .map(|_| ())
    }

    /// Waits until the invitation's time is up, or it was cancelled. A used one lasts as long, for a device that missed the
    /// answer.
    pub(crate) async fn over(&self) {
        let mut state = self.state.clone();
        while let Ok(Ok(())) = timeout_at(self.lasts.until.into(), state.changed()).await {}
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
    /// Gives it a short code too, and returns the code for the door that takes it.
    pub(crate) fn with_code(mut self, code: ShortCode) -> (Self, CodeOffer) {
        let (sender, wrong) = watch::channel(0);
        self.code = Some(Code {
            digits: code.to_string(),
            wrong,
        });
        let offer = CodeOffer {
            code,
            wrong: sender,
            secret: self.secret,
            lasts: self.lasts,
            state: self.state.clone(),
            invitations: self.invitations.clone(),
        };
        (self, offer)
    }

    /// The pairing link, or the ticket alone when the host has no pairing page. Show it as a QR code and as text to
    /// copy. Whoever sees it first can use it, so keep it out of logs.
    pub fn link(&self) -> &str {
        &self.link
    }

    /// The short code, as `4821 5932 0718`, when it was made with one. Whoever types it first can use the invitation, so
    /// keep it out of logs.
    pub fn code(&self) -> Option<&str> {
        self.code.as_ref().map(|code| &*code.digits)
    }

    /// Waits until the short code stops working, and says whether that is because wrong ones were tried too often: `true`
    /// after the third. The link then still works. `false` when the whole invitation has ended, and at once when it has no
    /// code.
    pub async fn code_voided(&self) -> bool {
        let Some(code) = &self.code else {
            return false;
        };
        let mut wrong = code.wrong.clone();
        select! {
            biased;
            // An error is the host letting go of the code.
            tried = wrong.wait_for(|wrong| *wrong >= MOST_WRONG) => tried.is_ok(),
            _ = self.paired() => false,
        }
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
    pub fn cancel(&self) {
        let Some(invitations) = self.invitations.upgrade() else {
            return;
        };
        // A used one stays, for a device that missed the answer.
        invitations.lock().retain(|entry| {
            !entry.secret.matches(&self.secret) || matches!(*entry.state.borrow(), State::Used(_))
        });
    }
}
