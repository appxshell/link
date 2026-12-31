//! link.xshell for Rust programs: connects a person's devices directly, or through a relay when no direct path opens, on
//! [iroh].
//!
//! A program embeds this crate to play one of two roles: a [`Host`], which keeps a roster of trusted devices and accepts
//! them, or a [`Client`], which joins hosts and connects to them. It needs neither NSH nor a screen.
//!
//! `docs/reference/` describes this interface with examples. This file is all of it: what link-core has beyond these names
//! is link's own and changes without notice.

/// The `http` crate whose requests and answers [`Client::fetch`] and [`Host::serve`] take and give.
pub use link_core::http;
/// The iroh this crate is built with. Its stream types are part of this interface, so take it from here: another version's
/// types would not match.
pub use link_core::iroh;
pub use link_core::{
    Body, ChangeError, Changes, Client, ClientConfig, CodeError, ConnectError, Device,
    DeviceConnection, DevicePresence, FindError, ForgetError, FoundHost, Host, HostConfig,
    HostDevice, InvalidCode, InvalidLink, Invitation, JoinedHost, KeyStore, ManageError,
    Management, ManagementRequest, NOT_PAIRED, PairError, PairingLink, Path, Platform, Presence,
    ShortCode, StartError, StreamError,
};
