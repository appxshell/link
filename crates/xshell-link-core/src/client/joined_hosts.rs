//! A client's own list of the hosts it has joined, and the file it lives in.

use std::{
    collections::BTreeSet,
    net::SocketAddr,
    sync::{Arc, Weak},
    time::SystemTime,
};

use iroh::{EndpointAddr, EndpointId, TransportAddr};
use serde::{Deserialize, Serialize};

use super::ForgetError;
use crate::{
    control::HostAddress,
    discovery::ports_of,
    private_folder::{PrivateFolder, PrivateFolderError},
    saved_list::{ListFile, SavedList, SavedListError, unix_seconds},
};

/// A host this device has joined.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct JoinedHost {
    /// The host's identity.
    pub id: EndpointId,
    /// Its name, shown to people.
    pub name: String,
    /// When this device paired with it, to the second.
    #[serde(with = "unix_seconds")]
    pub joined: SystemTime,
    /// Where it was last known to be.
    addresses: BTreeSet<TransportAddr>,
}

impl JoinedHost {
    /// A host this device has joined just now.
    pub(super) fn new(name: String, address: EndpointAddr) -> Self {
        Self {
            id: address.id,
            name,
            joined: unix_seconds::now(),
            addresses: address.addrs,
        }
    }

    /// Where to look for it: where it was last known to be, and there at each port that it may be on by now.
    pub(super) fn address(&self) -> EndpointAddr {
        let mut address = self.last_known();
        for known in &self.addresses {
            if let TransportAddr::Ip(known) = known {
                let there = ports_of(self.id).map(|port| SocketAddr::new(known.ip(), port));
                address.addrs.extend(there.map(TransportAddr::Ip));
            }
        }
        address
    }

    fn last_known(&self) -> EndpointAddr {
        EndpointAddr {
            id: self.id,
            addrs: self.addresses.clone(),
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
struct HostsFile {
    version: u32,
    hosts: Vec<JoinedHost>,
}

impl ListFile for HostsFile {
    type Entry = JoinedHost;
    const NAME: &'static str = "hosts.json";
    const VERSION: u32 = 1;

    fn new(version: u32, hosts: Vec<JoinedHost>) -> Self {
        Self { version, hosts }
    }

    fn into_entries(self) -> Vec<JoinedHost> {
        self.hosts
    }
}

/// The joined hosts. Each change is saved before it counts.
#[derive(Debug)]
pub(super) struct JoinedHosts(Arc<SavedList<HostsFile>>);

/// The joined hosts for a task that may outlast the client for a moment. It doesn't hold on to the state folder, which
/// has to be free as soon as the client is gone.
#[derive(Debug, Clone)]
pub(super) struct WeakJoinedHosts(Weak<SavedList<HostsFile>>);

impl WeakJoinedHosts {
    /// `None` once the client is gone.
    pub(super) fn upgrade(&self) -> Option<JoinedHosts> {
        self.0.upgrade().map(JoinedHosts)
    }
}

impl JoinedHosts {
    /// Reads the list, empty when there is no file yet.
    pub(super) fn load(folder: Arc<PrivateFolder>) -> Result<Self, SavedListError> {
        SavedList::load(folder).map(|list| Self(Arc::new(list)))
    }

    pub(super) fn downgrade(&self) -> WeakJoinedHosts {
        WeakJoinedHosts(Arc::downgrade(&self.0))
    }

    /// Waits for a change that is being saved.
    pub(super) async fn at_rest(&self) {
        self.0.at_rest().await;
    }

    pub(super) fn hosts(&self) -> Vec<JoinedHost> {
        self.0.entries()
    }

    pub(super) fn host(&self, id: EndpointId) -> Option<JoinedHost> {
        self.0
            .read(|hosts| hosts.iter().find(|host| host.id == id).cloned())
    }

    /// Adds a host, in the place of what was known of it if it was joined before.
    pub(super) async fn add(&self, host: JoinedHost) -> Result<(), PrivateFolderError> {
        self.0
            .change(move |hosts| {
                hosts.retain(|known| known.id != host.id);
                hosts.push(host);
                Ok(())
            })
            .await
    }

    /// Remembers where a host is found from now on. Does nothing when that is known, or the host was forgotten meanwhile.
    pub(super) async fn found_at(
        &self,
        id: EndpointId,
        address: HostAddress,
    ) -> Result<(), ForgetError> {
        let known = self
            .host(id)
            .ok_or(ForgetError::UnknownHost(id))?
            .last_known();
        let address = address.after(&known);
        if address == known {
            return Ok(());
        }
        self.0
            .change(move |hosts| {
                let host = hosts
                    .iter_mut()
                    .find(|host| host.id == id)
                    .ok_or(ForgetError::UnknownHost(id))?;
                host.addresses = address.addrs;
                Ok(())
            })
            .await
    }

    pub(super) async fn remove(&self, id: EndpointId) -> Result<JoinedHost, ForgetError> {
        self.0
            .change(move |hosts| {
                let index = hosts
                    .iter()
                    .position(|host| host.id == id)
                    .ok_or(ForgetError::UnknownHost(id))?;
                Ok(hosts.remove(index))
            })
            .await
    }
}
