//! The digits a person types when a link can be neither scanned nor pasted.

use std::{fmt, str::FromStr};

/// A short code that a person typed. Get it with `text.parse()`.
///
/// Twelve digits. The first four say where the host left word of itself, which anyone can look at; the other eight are
/// the secret that both sides prove.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct ShortCode([u8; Self::LENGTH]);

/// The text isn't twelve digits.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("a short code is twelve digits")]
pub struct InvalidCode;

impl ShortCode {
    const LENGTH: usize = Self::PLACE + Self::SECRET;
    pub(crate) const PLACE: usize = 4;
    const SECRET: usize = 8;

    pub(crate) fn draw() -> Self {
        Self(std::array::from_fn(|_| rand::random_range(b'0'..=b'9')))
    }

    /// The digits that say where to look.
    pub(crate) fn place(&self) -> [u8; Self::PLACE] {
        let (place, _) = self.0.split_first_chunk().expect("a code is longer");
        *place
    }

    /// The digits that are never sent and never stored anywhere.
    pub(crate) fn secret(&self) -> &[u8] {
        &self.0[Self::PLACE..]
    }
}

/// Says nothing of the digits, which would otherwise end up in logs.
impl fmt::Debug for ShortCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ShortCode")
    }
}

/// Three groups of four, as people read them out.
impl fmt::Display for ShortCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (index, digit) in self.0.iter().enumerate() {
            if index > 0 && index % 4 == 0 {
                f.write_str(" ")?;
            }
            write!(f, "{}", char::from(*digit))?;
        }
        Ok(())
    }
}

impl FromStr for ShortCode {
    type Err = InvalidCode;

    fn from_str(text: &str) -> Result<Self, InvalidCode> {
        let digits = text
            .chars()
            .filter(|c| !c.is_whitespace() && *c != '-')
            .map(|c| c.is_ascii_digit().then_some(c as u8))
            .collect::<Option<Vec<u8>>>()
            .ok_or(InvalidCode)?;
        digits.try_into().map(Self).map_err(|_| InvalidCode)
    }
}

/// Why a host has no short code to give. A pairing link works all the same.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum CodeError {
    /// The host was started without a discovery service.
    #[error("no discovery service is set")]
    NoDiscovery,
    /// The host is on no relay, because it has none or reaches none now.
    #[error("the host is on no relay")]
    NoRelay,
    /// The discovery service didn't answer, or not as one does.
    #[error("the discovery service can't be reached: {0}")]
    DiscoveryUnreachable(#[source] Box<dyn std::error::Error + Send + Sync>),
    /// The places that were tried all belong to other hosts now, or somebody is taking them. Try again in an hour at the
    /// latest.
    #[error("the discovery service has no free place now")]
    NoFreePlace,
    /// The system gave no endpoint.
    #[error("the network can't be used: {0}")]
    Network(#[source] Box<dyn std::error::Error + Send + Sync>),
}
