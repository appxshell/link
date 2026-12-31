# link.xshell

link.xshell: App X Shell's device-to-device connections, built on iroh (link.xshell.app): direct connections first, a
relay as fallback, self-hostable. It is a platform-layer package that apps embed, not an app. The design is settled and
in `docs/`; in code there is so far pairing by link and by short code, connecting, finding a host on the local network, presence, HTTP requests and streams, managing a host from its devices, in
`link-core`, which programs use through `xshell-link-sdk` (Rust) and `xshell-link` (NSH apps), both with both roles,
with a sample host and a sample client.

Before changing anything, load the organization's skills: `bunx skills add appxshell/skills` (and `bunx skills add longbridge/nsh` for NSH work). They teach how to work at each stage. The rules (branches, commits, pull requests, languages, releases, names) are written only in [CONTRIBUTING](https://github.com/appxshell/.github/blob/main/CONTRIBUTING.md); this file adds only what is particular to this repository.

## Commands

They need Rust (rustup installs the toolchain `rust-toolchain.toml` names), Bun 1.5 or later, and the NSH CLI at the
version in `package.json` under `engines.nsh`.

- `bun install --frozen-lockfile`: once per clone. It also turns on the pre-commit hook, which fixes lint and formats
  staged files.
- `make check`: formatting, lint and types in Rust and TypeScript, the sample client as NSH checks an app, and
  `tools/gate.ts`. Reads only. In a new clone run it before the first commit and before `cargo test`: it generates the types that lint needs, and
  installs the ui.xshell that the sample client is built with.
- `make fix`: rewrites what `check` reports, where a tool can.
- `make test`: the Rust tests, the gate's own, and the sample client headless.
- On a Mac with the firewall on, `git config link.signingIdentity "<hash>"` once per clone, with a certificate of
  `security find-identity -v -p codesigning`: tests then run under one name (`tools/run-signed.sh`), and macOS asks once
  instead of for every build. Until its question is answered, tests can't connect and time out.
- `make check-target TARGET=<Rust target>`: whether the crates compile for a phone. CI runs it for Android; for iOS run it
  on a Mac, `TARGET=aarch64-apple-ios`.
- `nsh run examples/client`: opens the sample client.
- `cargo run -p sample-host -- --state-folder <folder>`: starts the sample host; [its README](examples/host/README.md)
  has the options and Docker.

## Working here

- The design pages in `docs/design/` are upstream of `docs/ARCHITECTURE.md` and of the code: behaviour changes there
  first. Like the architecture, they are English only.
- A result measured on real devices or networks goes into [docs/design/evidence.md](docs/design/evidence.md), and a
  design page it proves wrong changes in the same pull request. Don't state as fact what that page lists as unmeasured.
- Names: the public name is link.xshell, the repository appxshell/link, the package for NSH apps `xshell-link`, the crate
  for Rust programs `xshell-link-sdk`, the internal crate `link-core`, the relay program Link Relay. Never write "Link
  Shell": link has no app of its own (see `brand/naming.md` in appxshell/xshell.app).
- Say host and client as [docs/GLOSSARY.md](docs/GLOSSARY.md) defines them. There is no standalone link program.

## Constraints

- `link-core` and `xshell-link-sdk` never depend on NSH; `xshell-link` holds no connection logic, and its TypeScript
  only makes NSH's `Request` and `Response`. Nothing but those two
  packages uses `link-core`, the samples included.
- No screens in either package, and no ui.xshell outside the sample client.
- No app's name, protocol, permissions or push in any module. link carries requests, bytes and the peer device's identity,
  and proxies nothing.
- The package, a host built on it, and Link Relay are things people will run or host themselves: no telemetry, and nothing that only works against our relay.
- "App X Shell" and its logo are not licensed under Apache-2.0 (see `NOTICE`).

## Where to read

| Change                                                   | Read first                                                                             |
| -------------------------------------------------------- | -------------------------------------------------------------------------------------- |
| What link is for, its principles, the whole system       | [docs/design/README.md](docs/design/README.md)                                         |
| Keys, the roster, invitations, revocation                | [docs/design/identity-and-pairing.md](docs/design/identity-and-pairing.md)             |
| The short code, its proof, places                        | [docs/design/short-code.md](docs/design/short-code.md)                                 |
| ALPNs, streams, presence, discovery, platforms           | [docs/design/connections.md](docs/design/connections.md)                               |
| What an app can call today, link's files and formats     | [docs/reference/README.md](docs/reference/README.md)                                   |
| Anything an app calls, or has to show                    | [docs/design/interfaces.md](docs/design/interfaces.md)                                 |
| Anything that decides who gets in, or what a relay sees  | [docs/design/security.md](docs/design/security.md)                                     |
| `deploy/`, Link Relay, self-hosting                      | [docs/design/relay.md](docs/design/relay.md)                                           |
| Crates, folders, dependencies, seams, checks, milestones | [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md)                                           |
| Building the first milestone                             | [docs/specs/2026-12-22-first-connection.md](docs/specs/2026-12-22-first-connection.md) |
| What a term means                                        | [docs/GLOSSARY.md](docs/GLOSSARY.md)                                                   |
| Why a hard-to-undo choice was made                       | [docs/decisions/README.md](docs/decisions/README.md)                                   |
