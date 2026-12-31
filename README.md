# link.xshell

English | [简体中文](README.zh.md)

![link.xshell](docs/social-preview.png)

Device-to-device connections for App X Shell apps, built on [iroh](https://github.com/n0-computer/iroh): direct
connections first, a relay as fallback, and you can host the relay yourself. link is not an app: it is a package that
apps embed. Website: link.xshell.app.

The code has only begun: a device pairs with a host by a one-time link and sends it requests, directly or through a
relay. Rust programs can play both roles and NSH apps the client ([reference](docs/reference/README.md)). A
[sample host](examples/host/README.md) for the terminal and a [sample client](examples/client/README.md) show it. It has
been tried on computers, also through a relay on a public server, but not yet on phones. The design is settled and
written down in [Design docs](#design-docs).

## How it works

- **Host and client.** The same package has two roles. A host is an app's always-on program on a computer or a server,
  such as DSH's server: it keeps its list of trusted devices and accepts pairing and connections. A client is the app
  people see, on a phone or a computer. There is no standalone link program to install; keeping the host running is up
  to the app.
- **No accounts.** Each app that embeds link has its own key pair, kept in the system keychain, or on a server without
  one, in a file only its user can read. Its public key is its identity, so two apps on one computer are two identities.
- **Pairing.** The host shows a QR code, and scanning it with the phone's camera opens the app to join. A host without a
  screen prints it in the terminal, with the same link as text to paste on a computer. Where neither works, it can show
  a short code of twelve digits to type; that needs a discovery service, and ours isn't up yet. Pairing is per app: with
  DSH and another shell on one computer, your phone pairs with each.
- **Managing devices.** Paired devices can invite, rename and revoke devices. Revoking one ends its connections at once.
- **Your app's own protocol.** Apps exchange HTTP requests, with bodies that can stream, or run a
  protocol of their own on two-way streams. Each carries the identity of the device on the other end, and the host decides
  what that device may do. link proxies nothing: the app itself answers.
- **Direct first, relay as fallback.** Devices connect through a relay, then iroh tries to punch a direct path. Once
  that works, traffic stops going through the relay.
- **End-to-end encrypted.** Connections are QUIC with TLS 1.3 between the two devices. A relay forwards only
  ciphertext; it can see IP addresses, device identities, connection times and traffic volume, not content.
- **Self-hostable.** We will run Link Relay, a public relay in Singapore, since most users are in Singapore and
  Southeast Asia; so far one runs for development only. Any iroh relay works: change one setting to use
  [your own](deploy/README.md). No telemetry, and nothing that only works against our relay.
- **No push notifications.** link doesn't send them; each app does its own. Hosting your own Link Relay doesn't affect
  an app's push notifications.

## What it holds

What each part is for, and how far it is, is in [the architecture](docs/ARCHITECTURE.md#what-link-delivers).

- `xshell-link-sdk` (`crates/xshell-link-sdk`): the crate for Rust programs, with identity, the trusted-device list, pairing, presence and the host
  and client roles. It doesn't depend on NSH, so a Rust server uses it directly, on headless Linux and in Docker too.
- `xshell-link` (the repository's root): a Rust nshm with a TSX API for NSH apps (`nsh add github:appxshell/link`).
  It has no screens: an app writes its own.
- `link-core` (`crates/link-core`): what both are built on. It is link's own; programs don't use it.
- `examples/`: a headless sample host and a minimal client app with its own screens, to verify the first stage and as a reference for each
  shell.
- `deploy/`: the configuration of Link Relay, the relay we will run, and of its discovery service, with the
  [guide to hosting your own](deploy/README.md).

## Design docs

Written for contributors and agents, in English:

- [Design overview](docs/design/README.md): goals, principles and the whole system, with a page each for
  [identity and pairing](docs/design/identity-and-pairing.md), [connections](docs/design/connections.md),
  [interfaces](docs/design/interfaces.md), [security](docs/design/security.md) and [the relay](docs/design/relay.md)
- [Architecture](docs/ARCHITECTURE.md): the crates and folders, what each owns, and the milestones
- [Decisions](docs/decisions/README.md): why it is built this way
- [Evidence](docs/design/evidence.md): what is verified, and what still has to be measured

## Where it sits

ui.xshell and link.xshell are App X Shell's platform layer: the shells are built on them, and neither is an app of its
own. DSH Shell is the first user: DSH's server embeds link as the host, and DSH on your phone and your desktop embeds
it as a client. DSH Shell is built on DeepSeek Harness and is not an official DeepSeek product.

## Platforms

iOS, Android, macOS, Windows and Linux are supported first. The browser comes later as best effort; it can only
connect through a relay.

## Phase 1 goal

A phone on cellular data reaches a sample host that embeds link on a computer, through the Singapore relay or directly
on the same network, exchanges HTTP requests and two-way streams, and shows which path it uses.

## License

Apache-2.0. The "App X Shell" name and logo are not licensed under Apache-2.0 (see [NOTICE](NOTICE)).
