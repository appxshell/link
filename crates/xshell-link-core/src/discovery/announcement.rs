//! A host saying where it is on the local network.

use std::{error::Error, fmt};

use iroh::Endpoint;
use mdns_sd::ServiceInfo;

use super::{Mdns, SERVICE, name_of};

/// Says on every network of this computer where the host is, until it is dropped: on the start, when somebody asks, and
/// when the computer's addresses change.
pub(crate) struct Announcement {
    mdns: Mdns,
}

impl Announcement {
    pub(crate) fn start(host: &Endpoint) -> Result<Self, Box<dyn Error + Send + Sync>> {
        let sockets = host.bound_sockets();
        // The same for IPv4 and IPv6, unless the host's own port was taken.
        let socket = sockets.iter().find(|socket| socket.is_ipv4());
        let socket = socket.or(sockets.first()).ok_or("the host has no port")?;
        let name = name_of(host.id());
        let mut service = ServiceInfo::new(
            SERVICE,
            &name,
            &format!("{name}.local."),
            (),
            socket.port(),
            None,
        )?
        .enable_addr_auto();
        // Nobody else has the name, so there is no need to ask first whether it is free.
        service.set_requires_probe(false);
        let mdns = Mdns::start()?;
        mdns.0.register(service)?;
        Ok(Self { mdns })
    }

    /// Tells the network that the host isn't there any more.
    pub(crate) fn end(&self) {
        self.mdns.end();
    }
}

impl fmt::Debug for Announcement {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Announcement").finish_non_exhaustive()
    }
}
