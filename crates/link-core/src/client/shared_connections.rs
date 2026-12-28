//! One connection for each host and app protocol, which a client's requests and streams share.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, PoisonError},
};

use iroh::{EndpointId, endpoint::Connection};
use tokio::sync;

type Place = Arc<sync::Mutex<Option<Shared>>>;

#[derive(Debug, Default)]
pub(super) struct SharedConnections(Mutex<HashMap<EndpointId, HashMap<Vec<u8>, Place>>>);

#[derive(Debug)]
struct Shared {
    connection: Connection,
    /// How often the host had been lost when the connection was made.
    losses: u64,
}

impl SharedConnections {
    /// The connection to `host` on `alpn`, or one that `connect` makes, for all who wait for it.
    ///
    /// One from before the host was last lost isn't given out again: it may be dead without showing it yet. Whoever has
    /// it keeps it.
    pub(super) async fn get<E>(
        &self,
        host: EndpointId,
        alpn: &[u8],
        losses: impl Fn() -> u64,
        connect: impl Future<Output = Result<Connection, E>>,
    ) -> Result<Connection, E> {
        let place = {
            let mut places = self.0.lock().unwrap_or_else(PoisonError::into_inner);
            let of_host = places.entry(host).or_default();
            Arc::clone(of_host.entry(alpn.to_vec()).or_default())
        };
        let mut shared = place.lock().await;
        if let Some(Shared {
            connection,
            losses: then,
        }) = &*shared
            && connection.close_reason().is_none()
            && *then == losses()
        {
            return Ok(connection.clone());
        }
        let losses = losses();
        let connection = connect.await?;
        *shared = Some(Shared {
            connection: connection.clone(),
            losses,
        });
        Ok(connection)
    }

    /// Lets go of a host's connections. Each closes once its last stream is dropped.
    pub(super) fn forget(&self, host: EndpointId) {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&host);
    }
}
