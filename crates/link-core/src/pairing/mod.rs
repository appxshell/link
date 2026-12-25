//! Pairing: the invitations a host has open, the link that hands one over, and the protocol that uses it up.
//!
//! The formats are in `docs/reference/pairing.md`. Nothing here changes the roster: the host does, between a request
//! and its answer.

mod invitations;
mod link;
mod protocol;
mod secret;

pub use invitations::Invitation;
pub(crate) use invitations::{Claimed, Invitations};
pub use link::{InvalidLink, PairingLink};
pub(crate) use link::{PairingPage, Ticket};
pub(crate) use protocol::{ALPN, Answer, AskError, Refusal, Request, ask, receive};
