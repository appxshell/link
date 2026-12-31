//! The one client and the one host that an app may run: starting, stopping, and work on the runtime's threads.

use std::{
    path::PathBuf,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::Duration,
};

use nsh_core::prelude::*;
use tokio::{sync, time::sleep};
use xshell_link_core::{StartError, iroh::RelayUrl};

use crate::failure::start_failed;

/// What runs while a role is started.
pub(crate) trait Running: Send + Sync + 'static {
    /// Tells the others and lets go of everything outside itself.
    fn stop(&self) -> impl Future<Output = ()> + Send;
}

/// A role of this app: it runs once at a time, and can stop and start again.
pub(crate) struct Role<T> {
    /// Held by whoever starts or stops it.
    turn: Arc<sync::Mutex<()>>,
    running: Arc<Mutex<Option<Arc<T>>>>,
}

impl<T> Clone for Role<T> {
    fn clone(&self) -> Self {
        Self {
            turn: Arc::clone(&self.turn),
            running: Arc::clone(&self.running),
        }
    }
}

impl<T> Default for Role<T> {
    fn default() -> Self {
        Self {
            turn: Arc::default(),
            running: Arc::default(),
        }
    }
}

impl<T: Running> Role<T> {
    pub(crate) fn get(&self) -> Option<Arc<T>> {
        self.lock().clone()
    }

    /// Starts it, or leaves the one that runs alone. Says whether it is new.
    pub(crate) async fn start(
        self,
        start: impl Future<Output = Result<T, StartError>> + Send + 'static,
    ) -> Result<bool, StartError> {
        off_engine(async move {
            let _turn = self.turn.lock().await;
            if self.get().is_some() {
                return Ok(false);
            }
            let started = start.await?;
            *self.lock() = Some(Arc::new(started));
            Ok(true)
        })
        .await
    }

    /// Stops it, and returns once it can start again.
    pub(crate) async fn stop(self) {
        off_engine(async move {
            let _turn = self.turn.lock().await;
            let Some(mut running) = self.lock().take() else {
                return;
            };
            running.stop().await;
            // Its folder is free once the last call that uses it has ended, and none lasts now.
            while let Err(used) = Arc::try_unwrap(running) {
                running = used;
                sleep(Duration::from_millis(10)).await;
            }
        })
        .await;
    }

    fn lock(&self) -> MutexGuard<'_, Option<Arc<T>>> {
        self.running.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The role's own folder in the app's data folder.
pub(crate) fn state_folder(name: &str) -> Result<PathBuf, JsError> {
    data_dir()
        .map(|folder| folder.join(name))
        .ok_or_else(|| start_failed("this app has no data folder to keep its key in"))
}

pub(crate) fn relays(addresses: Option<Vec<String>>) -> Result<Vec<RelayUrl>, JsError> {
    addresses
        .unwrap_or_default()
        .iter()
        .map(|address| address.parse())
        .collect::<Result<_, _>>()
        .map_err(|error| start_failed(format!("a relay is no address: {error}")))
}

/// Runs the core's work on the runtime's threads, so that no frame waits for it. The work goes on when nobody waits
/// for it any more.
pub(crate) async fn off_engine<T: Send + 'static>(
    work: impl Future<Output = T> + Send + 'static,
) -> T {
    match background(work).await {
        Ok(result) => result,
        Err(error) => match error.try_into_panic() {
            Ok(panic) => std::panic::resume_unwind(panic),
            // The runtime is shutting down, and drops this future too.
            Err(_) => std::future::pending().await,
        },
    }
}
