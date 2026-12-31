//! Pairing: the codes a host has made, what a code holds, and the protocol that uses it up.
//!
//! The formats are in `docs/reference/pairing.md`. Nothing here changes the roster: the host does, between a request and
//! its answer.

mod codes;
mod protocol;
mod secret;
mod ticket;

pub use codes::PairingCode;
pub(crate) use codes::{Claimed, Codes};
pub(crate) use protocol::{ALPN, Answer, AskError, Refusal, Request, ask, receive};
pub(crate) use ticket::{NotATicket, Ticket};
