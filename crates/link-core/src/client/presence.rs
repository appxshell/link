//! Whether each joined host can be reached now: one task for each stays in touch with it over the control protocol, and
//! remembers where the host says it is found.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::Duration,
};

use iroh::{Endpoint, EndpointId};
use tokio::{
    select,
    sync::{Notify, watch},
    time::{sleep, timeout},
};
use tokio_util::task::AbortOnDropHandle;
use tracing::warn;

use super::{ForgetError, joined_hosts::WeakJoinedHosts};
use crate::{
    connection::Path,
    control::{self, Ended, HostAddress, SILENCE},
};

/// How long a client waits before it looks for a lost host again. It doubles each time, up to the longest.
const SHORTEST_WAIT: Duration = Duration::from_secs(1);
const LONGEST_WAIT: Duration = Duration::from_secs(10);

/// Whether a joined host can be reached now, as this device sees it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Presence {
    /// This device has just begun to look for it.
    Connecting,
    /// It answers.
    Online {
        /// The way data travels to it now.
        path: Path,
        /// How long a message there and back takes on that path.
        round_trip: Duration,
    },
    /// It can't be reached. link can't tell a computer that is off from a program that isn't running. The client goes on
    /// looking for it.
    Offline,
    /// It doesn't trust this device any more. To come back, this device has to pair again.
    NotPaired,
}

/// Tells when the joined hosts, or the presence of one, have changed. From [`Client::changes`](super::Client::changes).
#[derive(Debug, Clone)]
pub struct Changes(watch::Receiver<()>);

impl Changes {
    /// Waits for a change since the last call, or since this was made; several count as one. `false` once the client is
    /// dropped.
    pub async fn next(&mut self) -> bool {
        self.0.changed().await.is_ok()
    }
}

/// The presence of every joined host.
#[derive(Debug)]
pub(super) struct Presences {
    endpoint: Endpoint,
    hosts: WeakJoinedHosts,
    followed: Mutex<HashMap<EndpointId, Followed>>,
    changed: watch::Sender<()>,
}

/// One host that a task stays in touch with, until this is dropped.
#[derive(Debug)]
struct Followed {
    shown: Shown,
    look_now: Arc<Notify>,
    task: AbortOnDropHandle<()>,
}

/// What is known of one host, which its task writes.
#[derive(Debug, Clone)]
struct Shown {
    known: Arc<Mutex<Known>>,
    changed: watch::Sender<()>,
}

#[derive(Debug, Clone, Copy)]
struct Known {
    presence: Presence,
    /// How often the host was online and then wasn't.
    losses: u64,
}

impl Shown {
    fn new(presence: Presence, losses: u64, changed: &watch::Sender<()>) -> Self {
        Self {
            known: Arc::new(Mutex::new(Known { presence, losses })),
            changed: changed.clone(),
        }
    }

    fn now(&self) -> Presence {
        self.lock().presence
    }

    fn losses(&self) -> u64 {
        self.lock().losses
    }

    fn set(&self, presence: Presence) {
        {
            let mut known = self.lock();
            if known.presence == presence {
                return;
            }
            let was_online = matches!(known.presence, Presence::Online { .. });
            if was_online && !matches!(presence, Presence::Online { .. }) {
                known.losses += 1;
            }
            known.presence = presence;
        }
        // Not under the lock: whoever is told may look at once.
        self.changed.send_replace(());
    }

    fn lock(&self) -> MutexGuard<'_, Known> {
        self.known.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Presences {
    pub(super) fn new(endpoint: Endpoint, hosts: WeakJoinedHosts) -> Self {
        Self {
            endpoint,
            hosts,
            followed: Mutex::default(),
            changed: watch::Sender::new(()),
        }
    }

    /// Begins to stay in touch with a host, or begins anew.
    pub(super) fn follow(&self, id: EndpointId) {
        let mut all = self.lock();
        // What was known of its connections before says nothing any more.
        let losses = all.get(&id).map_or(0, |before| before.shown.losses() + 1);
        let shown = Shown::new(Presence::Connecting, losses, &self.changed);
        let look_now = Arc::new(Notify::new());
        let task = follow(
            self.endpoint.clone(),
            self.hosts.clone(),
            id,
            shown.clone(),
            Arc::clone(&look_now),
        );
        let followed = Followed {
            shown,
            look_now,
            task: AbortOnDropHandle::new(tokio::spawn(task)),
        };
        all.insert(id, followed);
        drop(all);
        self.changed.send_replace(());
    }

    pub(super) fn unfollow(&self, host: EndpointId) {
        self.lock().remove(&host);
        self.changed.send_replace(());
    }

    pub(super) fn of(&self, host: EndpointId) -> Option<Presence> {
        self.lock().get(&host).map(|followed| followed.shown.now())
    }

    /// How often a host has been lost since it was joined, or since the client started.
    pub(super) fn losses(&self, host: EndpointId) -> u64 {
        self.lock()
            .get(&host)
            .map_or(0, |followed| followed.shown.losses())
    }

    /// Looks for a host at once if it is lost, because something shows that it is there.
    pub(super) fn look_now(&self, host: EndpointId) {
        if let Some(followed) = self.lock().get(&host)
            && !matches!(followed.shown.now(), Presence::Online { .. })
        {
            followed.look_now.notify_one();
        }
    }

    pub(super) fn changes(&self) -> Changes {
        Changes(self.changed.subscribe())
    }

    /// Leaves every host.
    pub(super) fn end(&self) {
        for followed in self.lock().values_mut() {
            followed.task.abort();
            // A place of its own: the task may still be writing to the one it has.
            followed.shown = Shown::new(Presence::Offline, 0, &self.changed);
        }
        self.changed.send_replace(());
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<EndpointId, Followed>> {
        self.followed.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Stays in touch with one host, and looks for it again each time it is lost.
async fn follow(
    endpoint: Endpoint,
    hosts: WeakJoinedHosts,
    id: EndpointId,
    shown: Shown,
    look_now: Arc<Notify>,
) {
    let mut wait = SHORTEST_WAIT;
    // Where the host is may have changed since the last time. Forgotten, it isn't looked for any more.
    while let Some(host) = hosts.upgrade().and_then(|hosts| hosts.host(id)) {
        // A host that needs longer to be reached than it may be silent is as good as offline.
        let reached = timeout(SILENCE, endpoint.connect(host.address(), control::ALPN)).await;
        let ended = match &reached {
            Ok(Ok(connection)) => {
                let online = |path, round_trip: Duration| {
                    // People read it in milliseconds; less would only be news for nobody.
                    let round_trip = Duration::from_millis(round_trip.as_millis().max(1) as u64);
                    shown.set(Presence::Online { path, round_trip });
                };
                let found_at = |address| save_address(&hosts, id, address);
                control::stay(connection, online, found_at).await
            }
            _ => Ended::Gone,
        };
        if ended == Ended::NotPaired {
            shown.set(Presence::NotPaired);
            // Only pairing again changes that, and then this device can connect again.
            look_now.notified().await;
            continue;
        }
        if matches!(shown.now(), Presence::Online { .. }) {
            wait = SHORTEST_WAIT;
        }
        shown.set(Presence::Offline);
        select! {
            () = sleep(wait) => wait = LONGEST_WAIT.min(wait * 2),
            () = look_now.notified() => wait = SHORTEST_WAIT,
        }
    }
}

async fn save_address(hosts: &WeakJoinedHosts, host: EndpointId, address: HostAddress) {
    let Some(hosts) = hosts.upgrade() else { return };
    match hosts.found_at(host, address).await {
        // Forgotten meanwhile.
        Ok(()) | Err(ForgetError::UnknownHost(_)) => {}
        // The host says it again the next time.
        Err(error) => warn!(%host, %error, "where the host is found is lost"),
    }
}
