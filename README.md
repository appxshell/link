# Link Shell

English | [简体中文](README.zh.md)

![Link Shell](docs/social-preview.png)

The cross-device connectivity layer of App X Shell, built on [iroh](https://github.com/n0-computer/iroh): direct connections first, relay as fallback, and you can host it yourself. The goal: as long as one server or computer is online, all your devices can reach each other. Website: link.xshell.app.

## How it works

- **No accounts.** Each device has its own key pair, kept in the system keychain. Its public key is its identity.
- **Pairing.** One always-on server or computer runs the node. A new device joins by scanning a QR code the node shows, and the node keeps the list of trusted devices.
- **Direct first, relay as fallback.** Devices connect through a relay, then iroh tries to punch a direct path. Once that works, traffic stops going through the relay.
- **End-to-end encrypted.** Connections are QUIC with TLS 1.3 between the two devices. A relay forwards only ciphertext; it can see IP addresses and traffic volume, not content.
- **Self-hostable.** We run a public relay in Singapore, since most users are in Singapore and Southeast Asia. Any iroh relay works: change one setting to use your own. No telemetry, and nothing that only works against our relay.

## Planned pieces

- `link-core`: a Rust crate with identity, the device list, pairing and the connection protocols
- `link-shell`: a Rust nshm that gives NSH apps a `fetch`-like API to services on other devices, raw streams for their own protocols, and a connection management UI built with ui.xshell
- `link-node`: the node that runs on a server or a computer: the device list, pairing, forwarding to local services it has registered, and optionally an embedded relay
- `deploy/`: deployment config for the public relay, which you can use to host your own

## Platforms

iOS, Android, macOS, Windows and Linux are supported first. The browser comes later as best effort; it can only connect through a relay.

## Phase 1 goal

A phone on cellular data reaches a local HTTP service on a computer running `link-node`: through the Singapore relay, or directly on the same network, and shows which.

## License

Apache-2.0.
