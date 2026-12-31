//! Connects a person's devices directly, or through a relay when no direct path opens, on [iroh].
//!
//! A program embeds this crate to play one of two roles: a [`Host`], which keeps a roster of trusted devices and accepts
//! them, or a [`Client`], which joins hosts and connects to them. It depends on neither NSH nor any app.
//!
//! `docs/reference/` describes this interface with examples, and `docs/ARCHITECTURE.md` what each module owns and which
//! are still to come.

mod client;
mod connection;
mod control;
mod discovery;
mod host;
mod identity;
mod name;
mod pairing;
mod private_folder;
mod roster;
mod saved_list;
mod start;

pub use client::{
    Changes, Client, ClientConfig, ConnectError, FindError, ForgetError, FoundHost, JoinedHost,
    PairError, Presence, RequestError, StreamError,
};
pub use connection::{NOT_PAIRED, Path};
pub use host::{CodeError, DeviceConnection, Host, HostConfig};
pub use identity::KeyStore;
/// The iroh this crate is built with. Its stream types are part of link-core's interface, so take it from here: another
/// version's types would not match.
pub use iroh;
pub use pairing::{InvalidCode, InvalidLink, Invitation, PairingLink, ShortCode};
pub use roster::{ChangeError, Device, Platform};
pub use start::StartError;
