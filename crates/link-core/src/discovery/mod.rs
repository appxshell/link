//! Finding a paired host on the same network by mDNS, when the addresses known of it are old and there is no relay.
//!
//! The host announces itself under a name that only who knows its identity can tell. What it says exactly is in
//! `docs/reference/local-network.md`.

mod announcement;
mod search;

use data_encoding::BASE32_NOPAD;
use iroh::EndpointId;
use mdns_sd::ServiceDaemon;

pub(crate) use self::{announcement::Announcement, search::LocalSearch};

/// What hosts are announced as, all of them alike.
const SERVICE: &str = "_xshell-link._udp.local.";

/// What a host is called on the local network. Made from its identity, so that its devices need nothing more to look
/// for it, and not the identity itself: a stranger who hears the name can't begin a connection with it.
fn name_of(host: EndpointId) -> String {
    let digest = blake3::derive_key("link.xshell 2026-12-26 local network name", host.as_bytes());
    BASE32_NOPAD.encode(&digest[..16]).to_ascii_lowercase()
}

/// The port a host tries first: one of those free for any program's use, picked by its identity. So nothing has to be
/// remembered, two hosts on one computer seldom want the same, and a device can tell it too.
pub(crate) fn port_of(host: EndpointId) -> u16 {
    const FIRST: u16 = 49152;
    let [high, low, ..] = *host.as_bytes();
    FIRST + u16::from_be_bytes([high, low]) % (u16::MAX - FIRST + 1)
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
