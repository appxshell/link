# Evidence

What the design rests on, and how sure each part is. A result from M0a is written into this page, and a design page
that turns out wrong is changed in the same pull request.

## Verified

Read in source code or official pages, not run or measured by us, unless the row says so.

| Fact                                                                                                                                                                                                     | Where                                                                       | Read       |
| -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------- | ---------- |
| iroh 1.0 came out on 2026-06-15 and promises a stable wire protocol and API within 1.x; 1.7.0 (2026-12-10) is the latest                                                                                 | iroh's 1.0 announcement, crates.io                                          | 2026-12-22 |
| A device is dialled by public key; it connects through a relay, then tries a direct path, and the relay steps out                                                                                        | iroh source                                                                 | 2026-12-18 |
| iroh needs Rust 1.91; NSH's main branch needs 1.97                                                                                                                                                       | Their `Cargo.toml`                                                          | 2026-12-22 |
| Relay ports 80, 443, UDP 7842 and 9090; `/healthz`; Let's Encrypt; per-connection rate limit; open, allowlist, denylist, shared token and HTTP callback access                                           | `iroh-relay` source and README                                              | 2026-12-22 |
| Stream limits, windows and priority as in [Connections](connections.md#streams)                                                                                                                          | noq 1.7 `config/transport.rs`                                               | 2026-12-22 |
| Keep-alive every 5 s; a direct path is given up after 15 s of silence, a relayed one after 30 s                                                                                                          | iroh `socket.rs`                                                            | 2026-12-22 |
| A connection lists its paths with relayed or not, selected or not, and round-trip time                                                                                                                   | iroh `endpoint/connection.rs`                                               | 2026-12-22 |
| In a browser iroh has only a relay address, no direct path                                                                                                                                               | iroh `endpoint.rs`                                                          | 2026-12-18 |
| Address lookup by DNS, in memory, by mDNS and by DHT exists; the last two are separate crates                                                                                                            | iroh source                                                                 | 2026-12-18 |
| n0's public relays are for development and hobby use: no SLA, unpublished limits, latest iroh only                                                                                                       | n0's documentation                                                          | 2026-12-18 |
| NSH links any crate through a Rust nshm; `async fn` is a promise in TSX; native tasks run on Tokio; `capabilities.network` covers `fetch`, WebSocket and `net.connect` only                              | NSH 0.10.0 documentation                                                    | 2026-12-18 |
| `nsh add github:` reads an nshm only at the repository's root; a root package that is also a workspace root works; a path dependency inside the repository is kept                                       | `nsh-cli` source: `nshm/fetch.rs`, `nshm/manifest.rs`, `rust_app/crates.rs` | 2026-12-22 |
| Cargo builds a root package that is also the workspace, and a program elsewhere can depend on `link-core` alone by Git                                                                                   | Tried with empty crates, Cargo 1.97                                         | 2026-12-22 |
| The root package also installs with a TSX export and a dependency on ui.xshell. An app that imports the export must use ui.xshell's `app-theme.json` as its theme, or `nsh check` fails inside ui.xshell | Tried with a throwaway component, NSH 0.10.1                                | 2026-12-23 |
| NSH refuses a TSX export named like the nshm's Rust module                                                                                                                                               | `nsh-cli` source: `nshm/manifest.rs`                                        | 2026-12-22 |
| NSH opens an app from links in its own scheme (`"schemes"`, `UrlScheme`); its documentation offers no QR code scanner                                                                                    | NSH documentation                                                           | 2026-12-22 |
| Nobody holds the crate names `link-core` and `xshell-link`                                                                                                                                               | crates.io                                                                   | 2026-12-22 |
| iroh is MIT or Apache-2.0, compatible with this repository's Apache-2.0                                                                                                                                  | iroh's license files                                                        | 2026-12-18 |

## To measure in M0a

Expected, not known. The design changes if one of these fails.

| Question                                                                                                                                                                                             | Expected                                               | Result                                                                                                                                                                               |
| ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| Does iroh connect from inside a Rust nshm on macOS, iOS and Android, sharing NSH's Tokio runtime?                                                                                                    | Yes                                                    |                                                                                                                                                                                      |
| Does the repository's structure install with `nsh add github:` and build in an empty app?                                                                                                            | Yes, by reading `nsh-cli`                              | Yes, on Linux with NSH 0.10.1 (2026-12-23): installed from this repository on GitHub into an empty app, which then passed `nsh check` and `nsh test`. Other systems are still to run |
| Do two processes on one computer that both embed link get a direct local path?                                                                                                                       | Yes                                                    |                                                                                                                                                                                      |
| From homes and mobile networks in Singapore and the main Southeast Asian countries: latency through the Singapore relay, how often a direct path opens, how long until a vanished host shows offline | Low latency; mostly direct; 10 to 15 seconds           |                                                                                                                                                                                      |
| How long a relayed host takes to show offline with link's own check                                                                                                                                  | 10 to 15 seconds, though iroh's own limit is 30        |                                                                                                                                                                                      |
| A sync stream's latency while a file stream runs, direct and relayed                                                                                                                                 | Priority protects it on a direct path, less on a relay |                                                                                                                                                                                      |
| What iOS and Android do to connections when the app leaves the screen, and when it returns                                                                                                           | Suspended soon after; reconnects                       |                                                                                                                                                                                      |
| Whether connecting on the same Wi-Fi makes iOS ask for local network access, and what link must declare                                                                                              | It asks                                                |                                                                                                                                                                                      |
| Where the key is kept on each platform, Android above all                                                                                                                                            | As in [Identity](identity-and-pairing.md#identity)     |                                                                                                                                                                                      |
| What one iroh endpoint costs in memory, battery and idle traffic, since each app has its own                                                                                                         | Little                                                 |                                                                                                                                                                                      |

Server and bandwidth prices are checked when the server is chosen. Whether iroh's wasm build runs inside NSH's web
runtime is left to M2.

### Devices and networks

- An iPhone and an Android phone with mobile data; installing on an iPhone needs an Apple developer account.
- A computer for the sample host.
- Home broadband, mobile networks of the main operators in Singapore and Southeast Asia, and an office or hotel Wi-Fi,
  which often blocks UDP.
- The Rust targets for iOS and Android, the `nsh` CLI, Xcode, and the Android SDK and NDK.

## Still open

Found while writing the plan down. Neither changes the structure; both must be settled before the part of M0 they
touch is built.

1. **How a device with only the short code finds the host.** A PAKE proves both sides know the six digits, but six
   digits don't say where the host is, and the first version has no discovery service. Recommended: in M0 a headless
   host prints the ticket as a line of text too, to paste where there is no camera, and the short code arrives with mDNS
   in M1, for devices on the same network. The alternative is a small meeting service beside the relay, which works from
   anywhere but is something more to write, run and self-host.
2. **How a phone scans the QR code.** NSH's documentation offers no scanner. Recommended: the QR code holds a link in
   the embedding app's own scheme, so the phone's camera opens the app with the ticket, and link needs no camera
   permission. An in-app scanner can come later.
