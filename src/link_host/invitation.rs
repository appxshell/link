//! An invitation as TSX holds it.

use std::{sync::Arc, time::SystemTime};

use link_core::Invitation;
use nsh_core::prelude::*;

use super::{Device, hosting};
use crate::role::off_engine;

/// An offer to pair one device. Letting go of it changes nothing: it stays good until a device uses it, it expires, it is
/// cancelled or the host stops.
#[class(interface)]
pub struct LinkInvitation(Arc<Invitation>);

impl LinkInvitation {
    pub(super) fn new(invitation: Invitation) -> Self {
        Self(Arc::new(invitation))
    }
}

#[class]
impl LinkInvitation {
    /// The pairing link, to show as a QR code and as text to copy; without a pairing page, the text alone. Whoever sees it
    /// first can use it, so keep it out of logs.
    #[getter]
    pub fn link(&self) -> String {
        self.0.link().to_owned()
    }

    /// The short code, as `"4821 5932 0718"`, or `null`. Whoever types it first can use the invitation.
    #[getter]
    pub fn code(&self) -> Option<String> {
        self.0.code().map(ToOwned::to_owned)
    }

    /// When it stops working.
    #[getter]
    pub fn expires(&self) -> SystemTime {
        self.0.expires()
    }

    /// Whether the host was on no relay when it made the link, which then works only for a device that can reach this
    /// computer directly, usually one on the same network.
    #[getter]
    pub fn local_only(&self) -> bool {
        self.0.local_only()
    }

    /// Waits until a device has paired with it, and resolves with that device; with `null` when it has ended unused.
    pub async fn paired(this: Instance<LinkInvitation>) -> Option<Device> {
        let invitation = this.with(|invitation| Arc::clone(&invitation.0));
        let device = off_engine(async move { invitation.paired().await }).await?;
        let hosting = hosting().ok()?;
        Some(Device::seen(&hosting.host, device))
    }

    /// Waits until the short code stops working. Resolves with `true` when wrong ones were tried too often, and then the
    /// link still works; with `false` when the whole invitation has ended, and at once when it has no code.
    pub async fn code_voided(this: Instance<LinkInvitation>) -> bool {
        let invitation = this.with(|invitation| Arc::clone(&invitation.0));
        off_engine(async move { invitation.code_voided().await }).await
    }

    /// Ends it now. A device whose pairing has already begun still gets in.
    pub fn cancel(&self) {
        self.0.cancel();
    }
}
