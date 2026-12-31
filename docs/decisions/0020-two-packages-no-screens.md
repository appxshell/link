# 0020 Two packages for programs, a core of link's own, and no screens

2026-12-31. Accepted. Supersedes [0008](0008-connection-ui-in-xshell-link.md), and changes what
[0002](0002-rust-core-and-nshm.md) says of who uses `link-core`.

## Context

Rust programs used `link-core` itself, so all it exposed was a promise to them, under a name that says "internal".
`xshell-link` had a connection UI, which tied every app to one look, and link to one commit of ui.xshell: when ui.xshell
changed its components, an app on the new ones couldn't embed link until link had moved too.

## Decision

- Programs use one of two packages: `xshell-link-sdk` from Rust, `xshell-link` from NSH apps.
- `link-core` is link's own. Only those two depend on it.
- Neither has screens. An app writes its own; the sample client has some to copy from.

## Why

`xshell-link-sdk` lists what is promised in one short file, and the rest of the core is free to change. Without screens,
link doesn't depend on ui.xshell, and an app chooses its look, its words and its version of ui.xshell.

The price: every app writes the screens and their words, and has to ask before it joins a host, which link did for it.
[The reference](../reference/link.md#what-the-app-has-to-do) says what an app must do.

## Turned down

- The core's interface in `xshell-link-sdk` itself, with `xshell-link` on top of that: one crate fewer, but what the nshm
  alone needs would be promised to Rust programs too.
- Screens as a third package: the tie to ui.xshell stays for whoever uses it, and DSH Shell, the one app so far, wants its
  own.
- NSH behind a feature of one crate: turned down in [0014](0014-nshm-at-the-repository-root.md) already.
