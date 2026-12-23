//! Connects a person's devices directly, or through a relay when no direct path opens, on [iroh].
//!
//! A program embeds this crate to play one of two roles: a host, which keeps a roster of trusted devices and accepts
//! them, or a client, which joins hosts and connects to them. It depends on neither NSH nor any app.
//!
//! There is nothing here yet but iroh itself. `docs/ARCHITECTURE.md` lists the modules to come and what each owns.

/// The iroh this crate is built with. Its stream types are part of link-core's interface, so take it from here: another
/// version's types would not match.
pub use iroh;
