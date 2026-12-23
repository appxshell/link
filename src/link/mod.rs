//! `Link`, as TSX sees it: roles, pairing, requests and streams.

use nsh_core::prelude::*;

// Linked, so that apps build the core with this package before `Link` has a function that calls it.
use link_core as _;

/// Connects this app to a person's other devices. It has no functions yet.
#[module]
pub struct Link;

#[module]
impl Link {}
