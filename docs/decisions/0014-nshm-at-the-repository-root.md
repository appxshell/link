# 0014 The nshm is the repository's root package

2026-12-22. Accepted.

## Context

The plan put the two crates side by side, as `crates/link-core` and `nshm/xshell-link`, and had apps install link with
`nsh add github:appxshell/link`. Those two don't fit together: for a Git repository, `nsh` reads the `Cargo.toml` and
`nsh.json` at the root and has no way to name a folder (`crates/nsh-cli/src/nshm/fetch.rs`; only NSH's own nshm are an
exception).

## Decision

The root `Cargo.toml` is both the `xshell-link` package and the Cargo workspace. `link-core` stays in
`crates/link-core`, and the root depends on it by path and version. The connection UI is exported as `xshell-link/ui`
from the `nsh.json` beside it.

## Why

Apps can install from GitHub before anything is published, which the first milestone needs. The root of appxshell/ui is
its nshm in the same way. NSH's own tests cover a root package that is also a workspace, and it keeps path dependencies
inside the repository. A Rust program still depends on `link-core` alone, since Cargo finds a crate anywhere in a Git
repository.

## Turned down

- `nshm/xshell-link` in a virtual workspace: installs only from crates.io or a local path.
- A repository for each: a change to the core and its TSX API would take two pull requests and two releases.
- One crate with NSH behind a feature: feature flags would guard what a separate crate guarantees, and a server would
  see TSX concerns in its interface.

## Checked

This record first rested on reading the source. On 2026-12-23 `nsh add github:appxshell/link` was run with NSH 0.10.1 on
Linux: it installs from the root, and the app checks and tests with it ([Evidence](../design/evidence.md)).
