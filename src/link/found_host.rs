//! A host found by its short code, as TSX holds it until the person has said whether to join it.

use std::sync::{Arc, Mutex, PoisonError};

use nsh_core::prelude::*;

use super::{JoinedHost, client, show_hosts};
use crate::{
    failure::{failed, left},
    role::off_engine,
};

/// The host that shows a short code, which it has proved. Nothing is joined yet: ask the person, with its name.
#[class(interface)]
pub struct FoundHost {
    name: String,
    /// `None` once the person has said no.
    host: Mutex<Option<Arc<link_core::FoundHost>>>,
}

impl FoundHost {
    pub(super) fn new(host: link_core::FoundHost) -> Self {
        Self {
            name: host.name().to_owned(),
            host: Mutex::new(Some(Arc::new(host))),
        }
    }
}

#[class]
impl FoundHost {
    /// The host's name, shown to people.
    #[getter]
    pub fn name(&self) -> String {
        self.name.clone()
    }

    /// Joins the host. Call it on the person's yes, and not later than the code lasts.
    pub async fn join(this: Instance<FoundHost>) -> Result<JoinedHost, JsError> {
        let found = this.with(|found| found.lock().clone()).ok_or_else(left)?;
        let client = client()?;
        let host = off_engine(async move { found.join().await })
            .await
            .map_err(failed)?;
        show_hosts();
        Ok(JoinedHost::seen(&client, host))
    }

    /// Lets go of the host without joining it, on the person's no. The code stays good for another try.
    pub fn leave(&self) {
        self.lock().take();
    }
}

impl FoundHost {
    fn lock(&self) -> std::sync::MutexGuard<'_, Option<Arc<link_core::FoundHost>>> {
        self.host.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
