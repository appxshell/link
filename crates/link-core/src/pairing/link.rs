//! What hands an invitation over: a link to the app's own site with the ticket after the `#`, or the ticket alone.

use std::{fmt, str::FromStr};

use iroh::{EndpointAddr, EndpointId};
use iroh_tickets::{ParseError, Ticket as _, endpoint::EndpointTicket};
use url::Url;

use super::secret::Secret;

/// What a device needs to use an invitation: where the host is, and the one-time secret.
#[derive(Debug, Clone)]
pub(crate) struct Ticket {
    pub(crate) secret: Secret,
    pub(crate) host: EndpointAddr,
}

impl iroh_tickets::Ticket for Ticket {
    /// The digit is the format's number. Base32 has no `1`, so it can't be mistaken for what follows.
    const KIND: &'static str = "link1";

    fn encode_bytes(&self) -> Vec<u8> {
        let mut bytes = self.secret.as_bytes().to_vec();
        bytes.extend(EndpointTicket::new(self.host.clone()).encode_bytes());
        bytes
    }

    fn decode_bytes(bytes: &[u8]) -> Result<Self, ParseError> {
        let (secret, host) = bytes
            .split_first_chunk::<{ Secret::LENGTH }>()
            .ok_or_else(|| ParseError::verification_failed("too short"))?;
        Ok(Self {
            secret: Secret::from_bytes(*secret),
            host: EndpointTicket::decode_bytes(host)?.into(),
        })
    }
}

/// The ticket alone, as text to paste.
impl fmt::Display for Ticket {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.encode_string())
    }
}

/// The page of the embedding app's own site that its pairing links lead to.
#[derive(Debug)]
pub(crate) struct PairingPage(Url);

impl PairingPage {
    /// `None` when `address` is no page a system would open an app for, or has a place for the ticket taken.
    pub(crate) fn parse(address: &str) -> Option<Self> {
        let page = Url::parse(address).ok()?;
        (page.scheme() == "https" && page.fragment().is_none()).then_some(Self(page))
    }

    /// The link that hands `ticket` over.
    pub(crate) fn link(&self, ticket: &Ticket) -> String {
        let mut link = self.0.clone();
        link.set_fragment(Some(&ticket.to_string()));
        link.into()
    }
}

/// A pairing link that a person scanned or pasted, or the ticket of one. Get it with `text.parse()`.
///
/// It leads to whoever made it, and anyone can make one: ask the person before [pairing](crate::Client::pair) with it.
#[derive(Debug, Clone)]
pub struct PairingLink(Ticket);

/// The text is no pairing link, or one in a format this version doesn't know.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("this is not a pairing link, or it comes from a newer version")]
pub struct InvalidLink;

impl PairingLink {
    /// The identity of the host it leads to.
    pub fn host_id(&self) -> EndpointId {
        self.0.host.id
    }

    pub(crate) fn ticket(&self) -> &Ticket {
        &self.0
    }
}

impl FromStr for PairingLink {
    type Err = InvalidLink;

    fn from_str(text: &str) -> Result<Self, InvalidLink> {
        // A terminal wraps a long link, and copying it brings the line breaks along.
        let text: String = text.split_whitespace().collect();
        let ticket = text.split_once('#').map_or(&*text, |(_, ticket)| ticket);
        Ticket::decode_string(ticket)
            .map(Self)
            .map_err(|_| InvalidLink)
    }
}
