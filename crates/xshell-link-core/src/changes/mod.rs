//! How a role tells the program that something it can look up has changed.

use tokio::sync::watch;

/// Tells when something that [`Host`](crate::Host) or [`Client`](crate::Client) can be asked has changed. It doesn't say
/// what: look again.
#[derive(Debug, Clone)]
pub struct Changes(watch::Receiver<()>);

impl Changes {
    /// Waits for a change since the last call, or since this was made; several count as one. `false` once the host or the
    /// client is dropped.
    pub async fn next(&mut self) -> bool {
        self.0.changed().await.is_ok()
    }
}

/// The other end: whoever changes something says so here.
#[derive(Debug, Clone)]
pub(crate) struct Changed(watch::Sender<()>);

impl Changed {
    pub(crate) fn new() -> Self {
        Self(watch::Sender::new(()))
    }

    /// Say it after the change, and not under its lock: whoever is told may look at once.
    pub(crate) fn tell(&self) {
        self.0.send_replace(());
    }

    pub(crate) fn changes(&self) -> Changes {
        Changes(self.0.subscribe())
    }
}
