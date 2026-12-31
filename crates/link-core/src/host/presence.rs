//! Which devices are there now: those that keep a control connection to the host.

use std::{
    collections::HashMap,
    sync::{Mutex, MutexGuard, PoisonError},
    time::Duration,
};

use iroh::EndpointId;

use crate::{changes::Changed, connection::Path};

/// Whether a device on the roster is there now, as its host sees it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DevicePresence {
    /// Its program is running and connected.
    Online {
        /// The way data travels to it now.
        path: Path,
        /// How long a message there and back takes on that path.
        round_trip: Duration,
    },
    /// It isn't. A phone's app is offline soon after it leaves the screen.
    Offline,
}

/// The devices that are there.
#[derive(Debug)]
pub(super) struct Presences {
    there: Mutex<There>,
    changed: Changed,
}

#[derive(Debug, Default)]
struct There {
    next: u64,
    /// Each device's control connections with what is known of them. It has two for a moment when it comes back before the
    /// host has noticed that it was gone.
    devices: HashMap<EndpointId, Vec<(u64, Option<DevicePresence>)>>,
}

/// One control connection's place among them. Dropping it gives the place up.
#[derive(Debug)]
pub(super) struct Visit<'a> {
    presences: &'a Presences,
    device: EndpointId,
    number: u64,
}

impl Presences {
    pub(super) fn new(changed: Changed) -> Self {
        Self {
            there: Mutex::default(),
            changed,
        }
    }

    pub(super) fn of(&self, device: EndpointId) -> DevicePresence {
        self.lock()
            .devices
            .get(&device)
            // The newest that has a path: one before it may be dead already.
            .and_then(|visits| visits.iter().rev().find_map(|(_, known)| *known))
            .unwrap_or(DevicePresence::Offline)
    }

    /// A device's control connection has begun.
    pub(super) fn begin(&self, device: EndpointId) -> Visit<'_> {
        let mut there = self.lock();
        let number = there.next;
        there.next += 1;
        there
            .devices
            .entry(device)
            .or_default()
            .push((number, None));
        Visit {
            presences: self,
            device,
            number,
        }
    }

    fn lock(&self) -> MutexGuard<'_, There> {
        self.there.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Visit<'_> {
    pub(super) fn show(&self, path: Path, round_trip: Duration) {
        let now = Some(DevicePresence::Online { path, round_trip });
        let news = {
            let mut there = self.presences.lock();
            let visits = there.devices.entry(self.device).or_default();
            visits
                .iter_mut()
                .find(|(number, _)| *number == self.number)
                .is_some_and(|(_, known)| std::mem::replace(known, now) != now)
        };
        if news {
            self.presences.changed.tell();
        }
    }
}

impl Drop for Visit<'_> {
    fn drop(&mut self) {
        {
            let mut there = self.presences.lock();
            if let Some(visits) = there.devices.get_mut(&self.device) {
                visits.retain(|(number, _)| *number != self.number);
                if visits.is_empty() {
                    there.devices.remove(&self.device);
                }
            }
        }
        self.presences.changed.tell();
    }
}
