# 0024 Packages are named for who uses them

2026-12-31. Accepted. Changes the names in [0002](0002-rust-core-and-nshm.md),
[0014](0014-nshm-at-the-repository-root.md) and [0020](0020-two-packages-no-screens.md), not what they decide. Older records
keep the names they were written with.

## Context

The packages were `link-core`, `xshell-link-sdk` for Rust programs and `xshell-link` for NSH apps. "SDK" doesn't say whose,
and the bare name looked like the main package, with the other as an extra. Nothing is published yet.

## Decision

| Before            | Now                | For                          |
| ----------------- | ------------------ | ---------------------------- |
| `xshell-link-sdk` | `xshell-link-rust` | Rust programs                |
| `xshell-link`     | `xshell-link-nsh`  | NSH apps                     |
| `link-core`       | `xshell-link-core` | Nobody: both are built on it |

Names that aren't a package's stay: hosts still announce `_xshell-link._udp` on the local network.

## Why

Each name says who the package is for, neither is the main one, and all three are found together.

The price: apps on the old names change their imports and dependencies once.

## Turned down

- `xshell-link` for both: a Cargo workspace can't hold two packages of one name, and NSH wants the name in `nsh.json` to be
  the Cargo package's.
- `core` for the internal crate: in Rust that is the name of the language's own library.
