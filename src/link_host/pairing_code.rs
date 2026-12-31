//! A pairing code as TSX holds it.

use std::{sync::Arc, time::SystemTime};

use nsh_core::prelude::*;
use xshell_link_core::DevicePresence;

use super::Device;
use crate::role::off_engine;

/// A code that lets one device pair with this host, made by `LinkHost.createCode`. Letting go of it changes nothing: it
/// stays good until a device uses it, it expires, it is cancelled or the host stops.
#[class(interface)]
pub struct PairingCode(Arc<xshell_link_core::PairingCode>);

impl PairingCode {
    pub(crate) fn new(code: xshell_link_core::PairingCode) -> Self {
        Self(Arc::new(code))
    }
}

#[class]
impl PairingCode {
    /// The code, to show as a QR code and as text to copy. Whoever sees it first can use it, so keep it out of logs.
    #[getter]
    pub fn text(&self) -> String {
        self.0.text().to_owned()
    }

    /// When it stops working.
    #[getter]
    pub fn expires(&self) -> SystemTime {
        self.0.expires()
    }

    /// Whether the host was on no relay when it made the code, which then works only for a device that can reach this
    /// computer directly, usually one on the same network.
    #[getter]
    pub fn local_only(&self) -> bool {
        self.0.local_only()
    }

    /// Waits until a device has paired with it, and resolves with that device; with `null` when it has ended unused. The
    /// device may come online a little later.
    pub async fn paired(this: Instance<PairingCode>) -> Option<Device> {
        let code = this.with(|code| Arc::clone(&code.0));
        off_engine(async move { code.paired().await })
            .await
            .map(|device| Device::new(device, DevicePresence::Offline))
    }

    /// Ends it now. A device whose pairing has already begun still gets in.
    pub fn cancel(&self) {
        self.0.cancel();
    }
}
