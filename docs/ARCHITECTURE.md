# link.xshell Architecture

link.xshell is a package that apps embed to connect a person's devices. Programs use one of two packages:
`xshell-link-sdk` from Rust, and `xshell-link`, an nshm with a TSX API, from [NSH](https://nsh.dev) apps. Neither has
screens. Under both is `link-core`, a pure Rust crate that does all the connecting and that no program uses itself.
The only thing we run is a relay. Terms are defined in [GLOSSARY.md](GLOSSARY.md).

The [design pages](design/README.md) are upstream of this file: what link does, and how it behaves on the wire, is
decided there; this file says how the code is organised. The code has only begun: a module, folder or file below
that isn't in the repository yet is where that code will go. What has been verified and what still waits for
measurement is in [design/evidence.md](design/evidence.md).

## Stack

**Language**: Rust for everything that connects; TypeScript only in the sample client and in the one file that makes NSH's `Request` and `Response`\
_Avoid_: connection logic in TSX, a Node binding, Swift or Kotlin bindings of iroh

**Transport**: [iroh](https://github.com/n0-computer/iroh) 1.x, used directly\
_Avoid_: a transport trait of our own over it ([decision 0015](decisions/0015-iroh-without-a-wrapper.md)), an HTTP proxy

**Async runtime**: Tokio, the one iroh and NSH both run on\
_Avoid_: a runtime of link's own inside an app that has one

**Packages**: for NSH apps a Rust nshm, installed with `nsh add github:appxshell/link`, later `nsh add xshell-link`; for
Rust programs the crate `xshell-link-sdk`\
_Avoid_: screens in a package, npm packages, a sidecar process, a standalone link program

**Sample client's screen**: ui.xshell components\
_Avoid_: controls written here, ui.xshell anywhere else

**Relay**: upstream `iroh-relay`, configured in `deploy/` and run by us as Link Relay\
_Avoid_: relay code in this repository, anything app-specific on it

**Rust version**: latest stable. `link-core` and `xshell-link-sdk` declare iroh's minimum as their `rust-version`, `xshell-link` declares NSH's

## What link delivers

link is two packages, and what it takes to use, run and try them. Everything below lives in this repository and moves
together (see [Upgrading](#upgrading)); nothing else is part of link.

| Part              | For                                           | How they get it                                                    | State                                                                                            |
| ----------------- | --------------------------------------------- | ------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------ |
| `xshell-link-sdk` | A Rust program, as host or client             | A Git dependency at a commit; crates.io from the first release     | Built                                                                                            |
| `xshell-link`     | An NSH app, as client                         | `nsh add github:appxshell/link`; `nsh add xshell-link` later       | Built. Playing host from TSX isn't                                                               |
| Link Relay        | Everyone, where no direct path opens          | Ours, or their own from `deploy/`                                  | Runs for development at `relay.link.xshell.app`; the public one is to come                       |
| Discovery service | Apps that pair by short code                  | Their own from `deploy/`; it is optional                           | Ready to deploy. Ours isn't up                                                                   |
| Sample host       | Trying link, and an example of a host in Rust | `cargo run -p sample-host`, or its Dockerfile. Never published     | Built                                                                                            |
| Sample client     | Trying link, and an example of an NSH app     | `nsh run examples/client`. Never published                         | Built; tried on a computer, not yet on a phone                                                   |
| Pairing page      | A phone that scans a pairing link             | `link.xshell.app/pair` for the sample; each app has one of its own | Written, in `examples/client/pairing-page/`; not published, so scanning doesn't open the app yet |
| Website and guide | People deciding on link or hosting a relay    | `link.xshell.app`                                                  | Not begun. The guide is in `deploy/`                                                             |
| Reference         | Developers and agents who embed link          | `docs/reference/`                                                  | Written for all that is built                                                                    |
| Agent skill       | Agents that embed link in an app              | `bunx skills add appxshell/link`                                   | Not begun                                                                                        |

`link-core` isn't in this list because nobody is to use it: it is inside both packages, and changes without notice. On
crates.io it will have to be published with them, and says so there.

The samples come as a pair: neither shows anything without the other. They are the only programs here, and no app
depends on them. The relay and the discovery service are upstream's programs; ours is only their configuration.

## Modules

| Module          | Where                     | What it is             | Owns                                                                                                                   |
| --------------- | ------------------------- | ---------------------- | ---------------------------------------------------------------------------------------------------------------------- |
| link-core       | `crates/link-core/`       | Rust library, internal | Identity, roster, pairing, control protocol, connections and streams, the host role and the client role                |
| xshell-link-sdk | `crates/xshell-link-sdk/` | Rust library           | What of link-core Rust programs may use: both roles, and iroh's types                                                  |
| xshell-link     | the repository root       | Rust nshm with TSX     | The TSX API over link-core, which app code may use which ALPN, following the app's lifecycle                           |
| sample host     | `examples/host/`          | Rust program           | A headless host on xshell-link-sdk alone: prints the pairing QR code and link, answers messages                        |
| sample client   | `examples/client/`        | NSH app                | The smallest client on xshell-link, installed by path as an app installs it, with the screens an app needs for joining |
| Link Relay      | `deploy/`                 | Docker Compose, config | How the relay and the optional discovery service are deployed, for us and for anyone hosting their own                 |
| website         | `website/`                | Astro site             | link.xshell.app, in English and Chinese: what link is; later the guide now in `deploy/`                                |

Who uses what:

```mermaid
flowchart TD
  server["An app's server, in Rust<br/>(headless Linux, Docker, desktop)"] --> sdk
  app["An NSH app<br/>(phone, desktop)"] --> nshm
  client["examples/client"] --> nshm
  host["examples/host"] --> sdk
  sdk["xshell-link-sdk<br/>Rust"] --> core["link-core<br/>internal"]
  nshm["xshell-link<br/>TSX API"] --> core
  nshm --> nsh["NSH"]
  core --> iroh["iroh"]
  core -. connects through .-> relay["Link Relay, or any iroh relay"]
```

- `link-core` depends on nothing in this repository, nor on NSH or ui.xshell. Only the two packages depend on it.
- A Rust program embeds `xshell-link-sdk = { git = "https://github.com/appxshell/link" }`. That crate only names what of
  `link-core` is public: a name added there is a promise, one that isn't there can change.
- `xshell-link` holds no connection logic. If a Rust host would need it too, it belongs in `link-core`.
- Neither package has screens or depends on ui.xshell. An app writes its own
  ([decision 0020](decisions/0020-two-packages-no-screens.md)), and the sample client shows one way.
- Nothing imports `examples/`, except the tests in `tests/`, which run the sample client. The examples use only what an
  app can: public interfaces, no internal path.
- No module names an app. What an app does with a device (its protocol, permissions, push) stays in the app.

## Layout

```
Cargo.toml                    package xshell-link, and the workspace: crates/*, examples/host
nsh.json                      the nshm's name, and the NSH it needs
package.json                  pins Bun and the NSH CLI, turns on the git hook, lists website/ as the workspace member
Makefile                      check, fix, test; check-target compiles the crates for a phone
src/                          xshell-link
  index.ts                    what apps import: the Rust modules, with fetch and serve
  http.ts                     requests and answers as NSH's own Request and Response, over the Rust modules
  lib.rs                      the #[native_module("xshell-link/native")] entry, nothing else
  link/                       the Link module: the client as TSX sees it
  link_host/                  the LinkHost module: the host as TSX sees it
  role, exchange, stream, failure   what both share: starting and stopping, bodies, streams, error codes
  access/                     which app or signed package may use which ALPN
  lifecycle/                  pausing and resuming with the app; key storage on Android
nsh-api/                      generated: xshell-link's API record (nsh compat record)
crates/xshell-link-sdk/       the names of link-core that Rust programs may use
crates/link-core/src/
  host/                       the host role: accepts, checks the roster, hands streams to the app
  client/                     the client role: joined hosts, connecting, reconnecting
  pairing/                    invitations: pairing link, ticket, one-time secret, short code and its proof
  changes/                    how a role tells the program that something changed
  exchange/                   requests and answers as HTTP/1.1, one of each on a stream
  control/                    the control protocol: presence, goodbye, addresses
  manage/                     the management protocol, and who may use it
  roster/                     a host's trusted devices, and the file they live in
  connection/                 the iroh endpoint, link's close codes, paths, the lines of link's own protocols
  discovery/                  finding a host whose address isn't known: on the local network, and by the service
  identity/                   the app's key and where it is stored
  name/                       which names can be shown to people
  start/                      why a role can't start
  saved_list/                 a list that is the same in memory as in its file: the roster, the joined hosts
  private_folder/             the state folder: closed to other users, one role at a time, files written whole
examples/host/                sample host
examples/client/              sample client with its own screens, and the page its pairing links lead to
tests/                        the sample client against a real host, headless
deploy/                       compose file and configuration for the relay and the discovery service
tools/                        gate.ts: the checks below that no other tool judges
docs/                         this file, GLOSSARY, design/, decisions/, specs/, reference/
website/                      link.xshell.app
skills/appxshell-link/        the skill for agents using link, generated in part from docs/reference/
```

- The nshm is the root package because `nsh add github:appxshell/link` reads the `Cargo.toml` and `nsh.json` at the
  repository's root and nowhere else ([decision 0014](decisions/0014-nshm-at-the-repository-root.md)).
- A folder is created when it gets its first file. A new top-level folder is added here first.
- No catch-all folders. A helper two modules of `link-core` need means a missing concept; name it in the glossary.

## Inside link-core

```mermaid
flowchart TD
  host --> pairing
  host --> control
  host --> manage
  client --> manage
  host --> exchange
  client --> exchange
  manage --> pairing
  manage --> control
  manage --> roster
  exchange --> connection
  exchange --> roster
  host --> changes
  client --> changes
  host --> roster
  client --> pairing
  client --> control
  host --> connection
  host --> discovery
  connection --> discovery
  client --> discovery
  pairing --> connection
  control --> connection
  client --> connection
  pairing --> roster
  host --> identity
  client --> identity
  client --> saved_list
  roster --> saved_list
  saved_list --> private_folder
  identity --> private_folder
```

- `host` and `client` are the two public entries, and never import each other. A program may use both, each with a state
  folder of its own.
- `pairing`, `control` and `manage` have the protocols and return results. They don't write the roster: `host` does,
  after asking its management policy.
- `connection` is the only module that creates an iroh endpoint. `host` has a second one for as long as a short code
  lasts, which speaks nothing but pairing. Every incoming connection passes `host`'s roster check
  before a stream reaches the app; only the two pairing ALPNs skip it.
- `private_folder` is the only module that touches files, on Tokio's blocking pool. `roster` alone changes the roster's
  file and `client` that of the joined hosts, both as a `saved_list`, and only the running role has them open. A
  host's own command line asks the running host.
- No module reads environment variables or picks a folder. The embedding program passes the key store, the state
  folder, the relay list, the discovery service and the ALPNs it accepts.

## Seams

**Key store** (`identity`): where the app's secret key is kept\
_Adapters_: the system keychain, a file only the user can read, a key the embedding program supplies (systemd
credentials, a Docker secret, Android)

**Management policy** (`host`): whether a paired device may add, rename or revoke devices\
_Adapters_: allow all (the default), the embedding program's callback

There is no transport seam. Tests run real iroh endpoints in one process, directly and through iroh's in-process test
relay, so nothing would vary across one. The discovery service is a web address, and tests give that of a small one of
their own, `crates/link-core/tests/support/discovery_service.rs`.

## Versions

- The version is written once, in `[workspace.package]` of the root `Cargo.toml`. All three crates take it
  from there and are released together, under one tag `vX.Y.Z`; `nsh.json` states none.
- iroh's stream types are part of `xshell-link-sdk`'s interface, so it re-exports `iroh`, and a new major version of
  iroh is a breaking release of link.
- An ALPN ends in its protocol's version (`xshell/link/ctl/1`). A change old peers can't read takes the next number,
  and a host accepts both while apps in the field still use the old one.
- Link Relay and the discovery service run the same iroh 1.x minor version as the current release of link.

### Upgrading

One pull request moves a dependency everywhere it is used. What is deployed or embedded follows once it has merged:

| What moves  | In the pull request                                                                                                                    | After it merges                                                                                                                                                 |
| ----------- | -------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| iroh        | `iroh`, `iroh-dns` and `iroh-relay` in `Cargo.toml`, `Cargo.lock`, both images in `deploy/compose.yaml`                                | Our relay takes the new `compose.yaml` ([how](../deploy/README.md#look-after-it)); check `/healthz`, and that a sample client and host connect through it alone |
| NSH         | The `nsh-*` crates, `engines.nsh` in `package.json`, `nsh` in both `nsh.json`, the version that the client's README names              | Apps that embed link move to that NSH before or together with link                                                                                              |
| ui.xshell   | Its commit in `examples/client/nsh.json`, and `examples/client/theme.json`, which is ui.xshell's `theme/app-theme.json` at that commit | Nothing: apps that embed link choose their own                                                                                                                  |
| link itself | The version in `Cargo.toml`                                                                                                            | An app moves `xshell-link-sdk` in its server and `xshell-link` in its interface to the same commit or release                                                   |

## Checks

`make check`, `make fix` and `make test` are the entry points; CI runs `check` and `test` on every pull request, on
Windows and Linux, and cross-compiles for Android. macOS and iOS aren't in CI, whose macOS runners are slow to come: run
`check`, `test` and `make check-target TARGET=aarch64-apple-ios` on a Mac before a release.

| Check                | Fails on                                                                                                                                                                                                                                                      |
| -------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Format and lint      | `cargo fmt`, Clippy warnings, `bun fmt`, `bun lint`                                                                                                                                                                                                           |
| NSH                  | `nsh check` on the sample client, which checks the TSX API as an app uses it, and installs the ui.xshell that the tests build against                                                                                                                         |
| Dependency direction | An NSH or ui.xshell crate anywhere in the dependency tree of `link-core` or `xshell-link-sdk`; anything but the two packages that depends on `link-core`; an export of a `.tsx` file or an NSH dependency in the root `nsh.json`; an app's name in any module |
| Versions             | An image in `deploy/` at another iroh minor version than link                                                                                                                                                                                                 |
| Layout               | A top-level folder that Layout above doesn't list                                                                                                                                                                                                             |
| Public interface     | A break in xshell-link's API without a breaking version (`nsh compat check`), from the first release on                                                                                                                                                       |

`nsh compat` came with NSH 0.11.0. It is not part of `make check` until there is a release to compare with.

Tests go through the public entries: a host and a client in one process, over a direct path and over a test relay.
Pairing, revocation and presence are tested there, not module by module. What needs real devices and networks is
walked by hand and recorded in [design/evidence.md](design/evidence.md). The TSX API is tested through the sample
client: `nsh test` gives an app no folder to keep a key in, so the way to a real host runs in `tests/`, on NSH's own
driver.

## Milestones

| Milestone                | Work                                                                                                                                                                                                                                                                                | Done when                                                                                                                 |
| ------------------------ | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------- |
| M0a Technical check      | On a branch, try the riskiest parts first: iroh inside an nshm on macOS, iOS and Android; two processes on one computer; the Singapore relay from homes and mobile networks                                                                                                         | Every row to measure in [evidence](design/evidence.md#to-measure-in-m0a) has a runnable example and a result written back |
| M0 First connection      | `xshell-link-sdk` and `xshell-link` with both roles, the two examples, one relay in Singapore and the sample client's pairing page, both under `link.xshell.app`                                                                                                                    | The criteria in [its spec](specs/2026-12-22-first-connection.md) pass                                                     |
| M1 Ready for others      | The first app (DSH Shell) connects through link; local network discovery (built); our own discovery service, and with it pairing by short code (built in `link-core`); `deploy/` with the guide to hosting a relay (written); a second relay region if users' locations call for it | DSH on a phone completes a conversation through link; someone who didn't build it hosts a relay from the guide alone      |
| M2 More apps, more kinds | File transfer with iroh-blobs; the browser as best effort, if iroh's wasm build runs inside NSH's web runtime; apps of one family sharing an identity, if repeated pairing proves a burden; an Android foreground service where an app needs background work                        | Set when M1 is done                                                                                                       |

M0a may change this file: what doesn't work there is changed here before M0 is built. What M0 needs from outside the
repository (a server, domain names, devices and networks) is in [design/relay.md](design/relay.md#what-it-needs) and
[design/evidence.md](design/evidence.md#devices-and-networks).
