//! Making invitations, for the host's own program and for the devices that manage it.

use std::{sync::Arc, time::Duration};

use iroh::{Endpoint, RelayMap, RelayMode};
use tokio::{sync::mpsc, time::timeout};

use super::code_door::{CodeDoor, CodeEndpoint, relay_of};
use crate::{
    discovery::Service,
    pairing::{
        CodeError, CodeOffer, Invitation, Invitations, MAX_CODE_LIFETIME, PairingPage, ShortCode,
        Ticket,
    },
};

/// How long an invitation waits for a relay before it does without.
const RELAY_PATIENCE: Duration = Duration::from_secs(10);

#[derive(Debug)]
pub(super) struct Inviter {
    pub(super) endpoint: Endpoint,
    /// Those the host may be at.
    pub(super) relays: RelayMap,
    pub(super) discovery: Option<Service>,
    /// Takes the way in for each short code.
    pub(super) codes: mpsc::Sender<CodeDoor>,
    pub(super) pairing_page: Option<PairingPage>,
    pub(super) invitations: Arc<Invitations>,
}

impl Inviter {
    pub(super) async fn invite(&self, lifetime: Duration) -> Invitation {
        let relayed = self.on_a_relay().await;
        self.open(lifetime, relayed, None).0
    }

    pub(super) async fn invite_with_code(
        &self,
        lifetime: Duration,
    ) -> Result<Invitation, CodeError> {
        let service = self.discovery.as_ref().ok_or(CodeError::NoDiscovery)?;
        if !self.on_a_relay().await {
            return Err(CodeError::NoRelay);
        }
        // The one the host is on, with what it takes to get in there.
        let relay = relay_of(&self.endpoint)
            .and_then(|relay| self.relays.get(&relay))
            .ok_or(CodeError::NoRelay)?;
        let relay = RelayMode::Custom(RelayMap::from_iter([relay]));
        let (endpoint, code) = CodeEndpoint::open(relay, service).await?;
        // From now on the time counts, and not from before the code could be used.
        let (invitation, offer) = self.open(lifetime.min(MAX_CODE_LIFETIME), true, Some(code));
        if let Some(offer) = offer {
            // Fails only once the host has stopped, and then the invitation has ended too.
            let _ = self.codes.send(endpoint.open_for(offer)).await;
        }
        Ok(invitation)
    }

    /// Waits for a relay, but not for long.
    async fn on_a_relay(&self) -> bool {
        // Without relays the wait would only ever run out.
        !self.relays.is_empty()
            && timeout(RELAY_PATIENCE, self.endpoint.online())
                .await
                .is_ok()
    }

    fn open(
        &self,
        lifetime: Duration,
        relayed: bool,
        code: Option<ShortCode>,
    ) -> (Invitation, Option<CodeOffer>) {
        let host = self.endpoint.addr();
        self.invitations.open(lifetime, !relayed, code, |secret| {
            let ticket = Ticket { secret, host };
            match &self.pairing_page {
                Some(page) => page.link(&ticket),
                None => ticket.to_string(),
            }
        })
    }
}
