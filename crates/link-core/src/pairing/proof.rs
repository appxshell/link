//! How a device and a host prove to each other that they have the same short code, without saying it.
//!
//! SPAKE2 turns the code's secret into a strong key that both have only when the secret is the same. Each then shows the
//! key by a hash of its own. Whoever listens learns nothing to try codes on, and whoever takes part tries one.

use blake3::Hasher;
use data_encoding::HEXLOWER;
use iroh::EndpointId;
use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error};
use spake2::{Ed25519Group, Identity, Password, Spake2};

use super::ShortCode;

/// What each side sends first.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Opening([u8; Self::LENGTH]);

impl Opening {
    /// A side's mark and a point of the curve.
    const LENGTH: usize = 33;
}

/// What shows that a side has the key.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Proof([u8; blake3::OUT_LEN]);

/// Who takes part, as their connection has proved. A man in the middle is another one to each side, so what the two sides
/// make of the same code differs.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Sides {
    pub(crate) device: EndpointId,
    /// The identity the host made for this code.
    pub(crate) host: EndpointId,
}

/// One side that has said its opening and waits for the other's.
pub(crate) struct Begun {
    pake: Spake2<Ed25519Group>,
    sides: Sides,
    own: Opening,
}

/// What both sides show, once they have the key.
#[derive(Debug)]
pub(crate) struct Proofs {
    pub(crate) device: Proof,
    pub(crate) host: Proof,
}

/// The other side's opening is none.
#[derive(Debug, thiserror::Error)]
#[error("the other side's opening is damaged")]
pub(crate) struct Damaged;

impl Sides {
    pub(crate) fn begin_as_device(self, code: &ShortCode) -> (Begun, Opening) {
        self.begin(code, Spake2::start_a)
    }

    pub(crate) fn begin_as_host(self, code: &ShortCode) -> (Begun, Opening) {
        self.begin(code, Spake2::start_b)
    }

    fn begin(
        self,
        code: &ShortCode,
        start: impl FnOnce(&Password, &Identity, &Identity) -> (Spake2<Ed25519Group>, Vec<u8>),
    ) -> (Begun, Opening) {
        let (pake, opening) = start(
            &Password::new(code.secret()),
            &Identity::new(self.device.as_bytes()),
            &Identity::new(self.host.as_bytes()),
        );
        let own = Opening(opening.try_into().expect("a SPAKE2 message has 33 bytes"));
        let begun = Begun {
            pake,
            sides: self,
            own,
        };
        (begun, own)
    }
}

impl Begun {
    pub(crate) fn finish_as_device(self, host: &Opening) -> Result<Proofs, Damaged> {
        let own = self.own;
        self.finish(host, &own, host)
    }

    pub(crate) fn finish_as_host(self, device: &Opening) -> Result<Proofs, Damaged> {
        let own = self.own;
        self.finish(device, device, &own)
    }

    fn finish(self, other: &Opening, device: &Opening, host: &Opening) -> Result<Proofs, Damaged> {
        let key = self.pake.finish(&other.0).map_err(|_| Damaged)?;
        let key: [u8; blake3::KEY_LEN] = key.try_into().expect("SPAKE2's key has 32 bytes");
        let sides = self.sides;
        // All of a fixed length but the first, of which there are two.
        let proof = |of: &[u8]| {
            let mut hasher = Hasher::new_keyed(&key);
            for part in [
                of,
                sides.device.as_bytes(),
                sides.host.as_bytes(),
                &device.0,
                &host.0,
            ] {
                hasher.update(part);
            }
            Proof(hasher.finalize().into())
        };
        Ok(Proofs {
            device: proof(b"device"),
            host: proof(b"host"),
        })
    }
}

/// In a time that doesn't tell how much of a proof was right.
impl PartialEq for Proof {
    fn eq(&self, other: &Self) -> bool {
        blake3::Hash::from_bytes(self.0) == blake3::Hash::from_bytes(other.0)
    }
}

macro_rules! in_hexadecimal {
    ($type:ty, $wrong:literal) => {
        impl Serialize for $type {
            fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
                to.serialize_str(&HEXLOWER.encode(&self.0))
            }
        }

        impl<'de> Deserialize<'de> for $type {
            fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
                let text = String::deserialize(from)?;
                HEXLOWER
                    .decode(text.as_bytes())
                    .ok()
                    .and_then(|bytes| bytes.try_into().ok())
                    .map(Self)
                    .ok_or_else(|| D::Error::custom($wrong))
            }
        }
    };
}

in_hexadecimal!(Opening, "an opening is 66 hexadecimal digits");
in_hexadecimal!(Proof, "a proof is 64 hexadecimal digits");
