//! Finding a host whose address isn't known.
//!
//! - One that this device has paired with, on the same network, by mDNS. The host announces itself under a name that only
//!   who knows its identity can tell. What it says exactly is in `docs/reference/local-network.md`.
//! - One that shows a short code, anywhere, by the discovery service. The host leaves word at a place that the code's first
//!   digits name, as `docs/reference/short-code.md` says.

mod announcement;
mod place;
mod search;
mod service;

use data_encoding::BASE32_NOPAD;
use iroh::EndpointId;
use mdns_sd::ServiceDaemon;

pub(crate) use self::{
    announcement::Announcement,
    place::{Place, Word},
    search::LocalSearch,
    service::{Service, ServiceError},
};

/// What hosts are announced as, all of them alike.
const SERVICE: &str = "_xshell-link._udp.local.";

/// What a host is called on the local network. Made from its identity, so that its devices need nothing more to look
/// for it, and not the identity itself: a stranger who hears the name can't begin a connection with it.
fn name_of(host: EndpointId) -> String {
    let digest = blake3::derive_key("link.xshell 2026-12-26 local network name", host.as_bytes());
    BASE32_NOPAD.encode(&digest[..16]).to_ascii_lowercase()
}

/// The ports a host tries, in this order, picked by its identity. So nothing has to be remembered, two hosts on one
/// computer seldom want the same, and a device can tell them too.
///
/// The first is one of those free for any program's use. Of these Windows keeps some back for itself, and which ones can
/// change when the computer starts. So the second comes from a range that no system hands out ports from.
pub(crate) fn ports_of(host: EndpointId) -> [u16; 2] {
    const FREE_FOR_ANY: u16 = 49152;
    const HANDED_OUT_BY_NONE: u16 = 16384;
    const MANY: u16 = 16384;
    let [a, b, c, d, ..] = *host.as_bytes();
    [
        FREE_FOR_ANY + u16::from_be_bytes([a, b]) % MANY,
        HANDED_OUT_BY_NONE + u16::from_be_bytes([c, d]) % MANY,
    ]
}

/// mDNS on a thread of its own, until this is dropped.
struct Mdns(ServiceDaemon);

impl Mdns {
    fn start() -> mdns_sd::Result<Self> {
        ServiceDaemon::new().map(Self)
    }

    /// Takes back what was announced, and ends the thread. Does nothing the second time.
    fn end(&self) {
        self.0.shutdown().ok();
    }
}

impl Drop for Mdns {
    fn drop(&mut self) {
        self.end();
    }
}
