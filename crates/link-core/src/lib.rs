//! Connects a person's devices directly, or through a relay when no direct path opens, on [iroh].
//!
//! Internal: link's two packages are built on it, `xshell-link-sdk` for Rust programs and `xshell-link` for NSH apps, and
//! programs use those. It has two roles: a [`Host`], which keeps a roster of trusted devices and accepts them, and a
//! [`Client`], which joins hosts and connects to them. It depends on neither NSH nor any app.
//!
//! `docs/reference/` describes both roles as programs meet them, and `docs/ARCHITECTURE.md` what each module owns and which
//! are still to come.

mod changes;
mod client;
mod connection;
mod control;
mod discovery;
mod exchange;
mod host;
mod identity;
mod manage;
mod name;
mod pairing;
mod private_folder;
mod roster;
mod saved_list;
mod start;

pub use changes::Changes;
pub use client::{
    Client, ClientConfig, ConnectError, FindError, ForgetError, FoundHost, HostDevice, JoinedHost,
    ManageError, PairError, Presence,
};
pub use connection::{NOT_PAIRED, Path, StreamError};
pub use control::DevicePresence;
pub use exchange::Body;
pub use host::{DeviceConnection, Host, HostConfig};
/// The `http` crate whose requests and answers [`Client::fetch`] and [`Host::serve`] take and give.
pub use http;
pub use identity::KeyStore;
/// The iroh this crate is built with. Its stream types are part of link-core's interface, so take it from here: another
/// version's types would not match.
pub use iroh;
pub use manage::{Management, ManagementRequest};
pub use pairing::{CodeError, InvalidCode, InvalidLink, Invitation, PairingLink, ShortCode};
pub use roster::{ChangeError, Device, Platform};
pub use start::StartError;
