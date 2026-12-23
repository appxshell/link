//! The sample host: the smallest headless program that embeds link-core. What it will do is the first milestone,
//! `docs/specs/2026-12-22-first-connection.md`.

// Linked, so that the example builds against the crate as a server does, before it has an interface to call.
use link_core as _;

fn main() {
    println!("The sample host links link-core, and does nothing else yet.");
}
