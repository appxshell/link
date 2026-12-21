# link.xshell

English | [简体中文](README.zh.md)

![link.xshell](docs/social-preview.png)

Device-to-device connections for App X Shell apps, built on [iroh](https://github.com/n0-computer/iroh): direct
connections first, a relay as fallback, and you can host the relay yourself. link is not an app: it is a package that
apps embed. Website: link.xshell.app.

## How it works

- **Host and client.** The same package has two roles. A host is an always-on service on a computer, such as DSH's
  host service: it keeps its list of trusted devices and accepts pairing and connections. A client is the app on your
  phone or another computer, such as DSH on your phone. There is no standalone link program to install; keeping a
  computer online is the host service's job.
- **No accounts.** Each app that embeds link has its own key pair, kept in the system keychain. Its public key is its
  identity, so two apps on one computer are two identities.
- **Pairing.** The host shows a QR code and a device scans it to join. Pairing is per app: with DSH and another shell
  on one computer, your phone pairs with each.
- **Your app's own protocol.** Each app runs its own protocol over link's streams: request and response, or a
  long-lived two-way stream. Every stream carries the identity of the device on the other end, and the host decides
  what that device may do. link does not proxy HTTP.
- **Direct first, relay as fallback.** Devices connect through a relay, then iroh tries to punch a direct path. Once
  that works, traffic stops going through the relay.
- **End-to-end encrypted.** Connections are QUIC with TLS 1.3 between the two devices. A relay forwards only
  ciphertext; it can see IP addresses and traffic volume, not content.
- **Self-hostable.** We run Link Relay, a public relay in Singapore, since most users are in Singapore and Southeast
  Asia. Any iroh relay works: change one setting to use your own. No telemetry, and nothing that only works against
  our relay.

## Planned pieces

- `link-core`: a Rust crate with identity, the trusted-device list, pairing, presence and the host and client roles.
  It doesn't depend on NSH, so a plain Rust host service can use it too.
- `xshell-link`: a Rust nshm with a TSX API for NSH apps (`nsh add github:appxshell/link`): the host and client roles,
  request and response, two-way streams, and a connection management UI built with ui.xshell.
- Link Relay: the relay we run, with the deployment config to host your own.
- `examples/`: a minimal host and a minimal client, to verify the first stage and as a reference for each shell.

## Where it sits

ui.xshell and link.xshell are App X Shell's platform layer: the shells are built on them, and neither is an app of its
own. DSH Shell is the first user: DSH's host service on your computer embeds link as the host, and DSH on your phone
embeds it as a client.

## Platforms

iOS, Android, macOS, Windows and Linux are supported first. The browser comes later as best effort; it can only
connect through a relay.

## Phase 1 goal

A phone on cellular data reaches a sample host that embeds link on a computer, through the Singapore relay or directly
on the same network, exchanges requests and two-way streams, and shows which path it uses.

## License

Apache-2.0. The "App X Shell" name and logo are not licensed under Apache-2.0 (see [NOTICE](NOTICE)).
