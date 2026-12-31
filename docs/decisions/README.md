# Decisions

Why the choices that are hard to undo were made. A record isn't rewritten; a new one supersedes it and says so.

The plan for link was settled as 23 numbered decisions between 2026-12-18 and 2026-12-22, before this repository had
any code. This table says where each one lives now.

| # in the plan | Decision                                                                                                | Record                                                                                              | Details                                                                |
| ------------- | ------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------- |
| 1             | The browser isn't supported first; best effort from M2                                                  | [0006](0006-native-first.md)                                                                        | [Platforms](../design/connections.md#platforms)                        |
| 2             | DSH's server embeds link and speaks DSH's own protocol; link never touches `dsh web`                    | [0005](0005-app-protocols-on-streams.md)                                                            | [Protocols](../design/connections.md#protocols)                        |
| 3             | No account system; a device's key is its identity                                                       | [0003](0003-no-accounts.md)                                                                         | [Identity](../design/identity-and-pairing.md#identity)                 |
| 4             | The first public relay is in Singapore; a second region follows users                                   | [0007](0007-one-open-relay.md)                                                                      | [Our relay](../design/relay.md#our-relay)                              |
| 5             | The public relay is open to everyone, rate limited per connection                                       | [0007](0007-one-open-relay.md)                                                                      | [Our relay](../design/relay.md#our-relay)                              |
| 6             | n0's relays are a fallback in development only                                                          | [0007](0007-one-open-relay.md)                                                                      | [Our relay](../design/relay.md#our-relay)                              |
| 7             | The connection UI lives in xshell-link, built from ui.xshell                                            | [0008](0008-connection-ui-in-xshell-link.md), superseded by [0020](0020-two-packages-no-screens.md) | [What an app shows](../design/interfaces.md#what-an-app-shows)         |
| 8             | No relay built into a host; self-hosting means a separate relay                                         | [0001](0001-package-not-program.md)                                                                 | [Ways to run](../design/relay.md#ways-to-run)                          |
| 9             | One roster per host; a device can join many hosts                                                       | [0004](0004-roster-per-host.md)                                                                     | [Roster](../design/identity-and-pairing.md#roster)                     |
| 10            | Apps use a Rust nshm with a TSX API, not pure TSX                                                       | [0002](0002-rust-core-and-nshm.md)                                                                  | [TSX](../design/interfaces.md)                                         |
| 11            | DSH's web version comes after the native ones, on link's browser support                                | [0006](0006-native-first.md)                                                                        | [Platforms](../design/connections.md#platforms)                        |
| 12            | App protocols run on link's own streams; no HTTP proxy                                                  | [0005](0005-app-protocols-on-streams.md)                                                            | [Streams](../design/connections.md#streams)                            |
| 13            | link is a package inside apps, not a program                                                            | [0001](0001-package-not-program.md)                                                                 | [The whole system](../design/README.md#the-whole-system)               |
| 14            | DSH's server is a separate Rust program on link-core; no Node binding                                   | [0002](0002-rust-core-and-nshm.md)                                                                  | [Host, in Rust](../design/interfaces.md#host)                          |
| 15            | Several apps on one computer each have an identity and pair separately                                  | [0004](0004-roster-per-host.md)                                                                     | [The whole system](../design/README.md#the-whole-system)               |
| 16            | link-core is pure Rust without NSH; xshell-link wraps it                                                | [0002](0002-rust-core-and-nshm.md)                                                                  | [Modules](../ARCHITECTURE.md#modules)                                  |
| 17            | A headless host prints a QR code and a six-digit short code; it is managed from paired devices          | [0009](0009-headless-pairing.md)                                                                    | [Pairing](../design/identity-and-pairing.md#pairing)                   |
| 18            | link-core tells the host when a device is revoked, with its identity                                    | [0012](0012-app-data-stays-with-the-host.md)                                                        | [Revocation](../design/identity-and-pairing.md#revocation)             |
| 19            | An app's push relay may share Link Relay's server; the code stays apart                                 | [0013](0013-no-push.md)                                                                             | [Our relay](../design/relay.md#our-relay)                              |
| 20            | link doesn't do push, and the docs say so without naming an app                                         | [0013](0013-no-push.md)                                                                             | [Ways to run](../design/relay.md#ways-to-run)                          |
| 21            | In the first version any paired device can manage devices; the host can restrict it by callback         | [0011](0011-any-paired-device-manages.md)                                                           | [Managing devices](../design/identity-and-pairing.md#managing-devices) |
| 22            | A headless key goes in the keychain if there is one, else a file only the user can read, or is supplied | [0010](0010-headless-key-storage.md)                                                                | [Identity](../design/identity-and-pairing.md#identity)                 |
| 23            | App data about a device is stored by the host's app; the roster holds five fields                       | [0012](0012-app-data-stays-with-the-host.md)                                                        | [Roster](../design/identity-and-pairing.md#roster)                     |

Two records came from laying out the repository, not from the plan:
[0014](0014-nshm-at-the-repository-root.md) and [0015](0015-iroh-without-a-wrapper.md).

Two more, on 2026-12-24, settle what the plan had left open about pairing:
[0016](0016-pairing-link.md) and [0017](0017-short-code-through-discovery.md). The second moves the short code of
decision 17 to M1.

[0018](0018-local-network-by-mdns.md), of 2026-12-26, says how a host is found on the local network, which the plan left
at "mDNS".

[0019](0019-twelve-digit-short-code.md), of 2026-12-29, says how long the short code is, how it is found and when a host
gives one. It changes the six digits of decision 17.

[0020](0020-two-packages-no-screens.md), of 2026-12-31, takes the connection UI out of link again (decision 7), and gives Rust
programs a package of their own in place of `link-core` (decisions 14 and 16).

[0021](0021-hosts-in-apps.md), of 2026-12-31, lets an NSH app be a host, has apps read state rather than events (decision
18), and says how a host is managed from its devices (decision 21).

[0022](0022-http-on-streams.md), of 2026-12-31, has apps exchange data by HTTP on link's streams, beside protocols of their
own (decision 12). link still proxies nothing.

[0023](0023-one-pairing-code.md), of 2026-12-31, leaves one way to pair, a code that is scanned or pasted in the app. It
supersedes 0016, 0017 and 0019, and with them the short code of decision 17.

[0024](0024-package-names.md), of 2026-12-31, names the packages `xshell-link-rust`, `xshell-link-nsh` and
`xshell-link-core`. The table above has their old names (decisions 7, 14, 16 and 18).
