# 0002 A pure Rust core, and an nshm around it

2026-12-21. Accepted.

## Context

Two kinds of program embed link: NSH apps on phones and computers, and servers that may run on headless Linux or in
Docker, where there is no NSH. DSH's server is a separate program in Rust.

## Decision

`link-core` is a Rust library that doesn't depend on NSH, and holds everything about connecting. `xshell-link` is a
Rust nshm that gives it a TSX API and adds the connection UI. Servers use `link-core` directly. There is no Node
binding.

## Why

iroh needs UDP, which NSH's TSX can't reach, so apps need Rust in any case. One core means a phone and a server run the
same code. App code stays TSX; the price is a Rust toolchain on app developers' machines and CI.

## Turned down

- A pure TSX package: impossible without UDP.
- One nshm that servers use too: it would bring NSH to a headless server.
- A Node binding: a second interface to keep in step, for a server that is written in Rust.
