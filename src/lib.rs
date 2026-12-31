//! link.xshell for NSH apps: a TSX API over [`xshell_link_core`]. It has no screens: those are the app's.
//!
//! This file only says what TSX can import. The rules for what belongs here and what belongs in xshell-link-core are in
//! `docs/ARCHITECTURE.md`.

use nsh_core::prelude::*;

mod exchange;
mod failure;
mod link;
mod link_host;
mod role;
mod stream;

pub use link::Link;
pub use link_host::LinkHost;

#[native_module("xshell-link-nsh/native")]
fn native(registry: &mut Registry) {
    registry.module::<Link>();
    registry.module::<LinkHost>();
}
