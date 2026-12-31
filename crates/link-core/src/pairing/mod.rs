//! Pairing: the invitations a host has open, the link or the short code that hands one over, and the protocols that use it
//! up.
//!
//! The formats are in `docs/reference/pairing.md` and `docs/reference/short-code.md`. Nothing here changes the roster: the
//! host does, between a request and its answer.

pub(crate) mod by_code;
mod invitations;
mod link;
mod proof;
mod protocol;
mod secret;
mod short_code;

pub use invitations::Invitation;
pub(crate) use invitations::{Claimed, CodeOffer, Invitations, MAX_CODE_LIFETIME, News, Offered};
pub use link::{InvalidLink, PairingLink};
pub(crate) use link::{PairingPage, Ticket};
pub(crate) use protocol::{ALPN, Answer, AskError, Refusal, Request, ask, receive};
pub use short_code::{CodeError, InvalidCode, ShortCode};
