//! Where in the discovery service a host leaves word for as long as a short code lasts, and what it says there.

use std::time::{SystemTime, UNIX_EPOCH};

use iroh::{EndpointId, RelayUrl, SecretKey};
use iroh_dns::pkarr::{SignedPacket, SignedPacketBuildError};

/// How long a place is one place, in seconds.
const HOUR: u64 = 60 * 60;

/// The name of the record, below the place's key.
const RECORD: &str = "_link";

/// How long other DNS servers may keep the record, in seconds. The service itself pays no regard to it, and link asks
/// nobody else.
const TTL: u32 = 30;

/// A key that anyone can derive from the digits and the hour. So anyone can look there, and write there too; but nobody
/// can take a place for longer than its hour.
#[derive(Debug)]
pub(crate) struct Place(SecretKey);

/// What a host leaves at a place: the identity it made for the code, and the relay that identity is on. No name, no address
/// of the host, and nothing made from the code's secret, since everybody can read it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Word {
    pub(crate) id: EndpointId,
    pub(crate) relay: RelayUrl,
}

impl Place {
    /// All that the digits can mean to someone whose clock is off by less than an hour, or who comes just after the hour:
    /// this hour's place at the front, then the last one's and the next one's.
    pub(crate) fn around_now(digits: [u8; 4]) -> [Self; 3] {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.as_secs() / HOUR);
        [now, now.saturating_sub(1), now + 1].map(|hour| Self::at(digits, hour))
    }

    fn at(digits: [u8; 4], hour: u64) -> Self {
        let place = [&digits[..], &hour.to_be_bytes()].concat();
        let key = blake3::derive_key("link.xshell 2026-12-29 short code place", &place);
        Self(SecretKey::from_bytes(&key))
    }

    pub(super) fn key(&self) -> EndpointId {
        self.0.public()
    }

    pub(super) fn sign(&self, word: &Word) -> Result<SignedPacket, SignedPacketBuildError> {
        let texts = [format!("id={}", word.id), format!("relay={}", word.relay)];
        SignedPacket::from_txt_strings(&self.0, RECORD, texts, TTL)
    }
}

impl Word {
    /// `None` when the record says something else.
    pub(super) fn read(record: &SignedPacket) -> Option<Self> {
        let texts = record.txt_records(RECORD);
        let value = |key| texts.iter().find_map(|text| text.strip_prefix(key));
        Some(Self {
            id: value("id=")?.parse().ok()?,
            relay: value("relay=")?.parse().ok()?,
        })
    }
}
