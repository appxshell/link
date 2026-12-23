//! link.xshell for NSH apps: a TSX API over [`link_core`], and from the first release for others, a connection UI.
//!
//! This file only says what TSX can import. The rules for what belongs here and what belongs in link-core are in
//! `docs/ARCHITECTURE.md`.

use nsh_core::prelude::*;

mod link;

pub use link::Link;

#[native_module("xshell-link")]
fn native(registry: &mut Registry) {
    registry.module::<Link>();
}
