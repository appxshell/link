//! The connections a host has with its devices now, so that revoking one can close them.

use std::{
    collections::HashMap,
    sync::{Mutex, MutexGuard, PoisonError},
};

use iroh::{
    EndpointId,
    endpoint::{Connection, WeakConnectionHandle},
};

use crate::connection::NOT_PAIRED;

/// Holds none of them open: a connection ends when the app drops it.
#[derive(Debug, Default)]
pub(super) struct OpenConnections(Mutex<Table>);

#[derive(Debug, Default)]
struct Table {
    next: u64,
    connections: HashMap<u64, (EndpointId, WeakConnectionHandle)>,
}

/// One connection's place in the table. Dropping it gives the place up.
#[derive(Debug)]
pub(super) struct Place<'a> {
    table: &'a OpenConnections,
    number: u64,
}

impl OpenConnections {
    pub(super) fn add(&self, connection: &Connection) -> Place<'_> {
        let mut table = self.lock();
        let number = table.next;
        table.next += 1;
        let entry = (connection.remote_id(), connection.weak_handle());
        table.connections.insert(number, entry);
        Place {
            table: self,
            number,
        }
    }

    /// Closes every connection of a device that is no longer trusted.
    pub(super) fn close(&self, device: EndpointId) {
        let of_device: Vec<Connection> = self
            .lock()
            .connections
            .values()
            .filter(|(id, _)| *id == device)
            .filter_map(|(_, connection)| connection.upgrade())
            .collect();
        for connection in of_device {
            connection.close(NOT_PAIRED, b"not paired");
        }
    }

    fn lock(&self) -> MutexGuard<'_, Table> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Drop for Place<'_> {
    fn drop(&mut self) {
        self.table.lock().connections.remove(&self.number);
    }
}
