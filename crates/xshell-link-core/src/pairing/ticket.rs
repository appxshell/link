//! What a pairing code says: where the host is, and the one-time secret.

use std::{fmt, str::FromStr};

use iroh::EndpointAddr;
use iroh_tickets::{ParseError, Ticket as _, endpoint::EndpointTicket};

use super::secret::Secret;

/// What a device needs to use a code. Prints as the code's text, and is read from it.
#[derive(Debug, Clone)]
pub(crate) struct Ticket {
    pub(crate) secret: Secret,
    pub(crate) host: EndpointAddr,
}

/// The text is no pairing code, or one in a format this version doesn't know.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NotATicket;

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

impl fmt::Display for Ticket {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.encode_string())
    }
}

impl FromStr for Ticket {
    type Err = NotATicket;

    fn from_str(text: &str) -> Result<Self, NotATicket> {
        // A terminal wraps a long code, and copying it brings the line breaks along.
        let text: String = text.split_whitespace().collect();
        Self::decode_string(&text).map_err(|_| NotATicket)
    }
}
