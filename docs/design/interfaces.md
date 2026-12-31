# Interfaces

What an embedding app calls. These are drafts: names and types are settled in `docs/reference/`, which is written
before each interface's code and is then the one source.

Rust and TSX offer the same shape: start a role, pair, then requests and streams that carry a device. An NSH app plays
the client; a host in TSX is for always-on NSH programs.

## Host, in Rust

What `xshell-link-sdk` gives a program that plays host. What is built is in the [reference](../reference/host.md): start and
stop, invitations by link and by short code, devices, and accepting connections. The rest is a draft.

| Group             | What it does                                                                                                                                                                                                |
| ----------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Start and stop    | Built. Stopping closes every connection; the goodbye before that comes with the control protocol                                                                                                            |
| Invitations       | Built: a pairing link, and with it a short code when a person asks for one                                                                                                                                  |
| Devices           | Built: list, rename, revoke                                                                                                                                                                                 |
| Events            | Paired, revoked, connected, disconnected, path changed between direct and relayed. Each carries the device's identity. So far an invitation tells when it is used, and a connection arrives with its device |
| Streams           | Built: a device's connection is handed over whole, as iroh's own type, with the device it comes from. The host accepts and opens streams on it, sets their priority and stops or resets them                |
| Paths             | For one device: direct or relayed now, and the round-trip time                                                                                                                                              |
| Management policy | An optional callback, asked before a paired device's request to invite, rename or revoke is carried out. Without it, all are allowed                                                                        |

Management requests from paired devices are handled inside `link-core`; a host implements nothing for them. A host's own
command line goes through the running host to use these, and never edits the roster file.

## Client, in Rust

The mirror image, built as far as the [reference](../reference/client.md) says: start and stop, join a host with a
pairing link or ticket, or with a short code once the person has seen the host's name, list joined hosts, their presence
and path, send one a request, open a stream or connect to it, forget one.

## TSX

As a client, built as the [reference](../reference/link.md) says: start, join a host with a pairing link, or with a
short code once the person has seen its name, the joined hosts with their presence and path, requests, two-way streams,
forget one. A stream is read piece by piece, `await stream.read()`, rather than through a listener: an app that is slow
holds the host back, and the end and the errors come where the bytes do. The rest is a draft:

```ts
import { Link } from "xshell-link";

// As a host: an always-on NSH program
await Link.host({ alpns: ["xshell/dsh/1"], pairingPage: "https://dsh.xshell.app/pair" });
Link.on("stream", (stream, device) => {}); // device.id and device.name come from the roster
Link.on("revoked", (device) => {}); // delete what the app kept for this device
const invitation = await Link.invite(); // the pairing link, for the QR code and to copy, and when it expires
```

- Not in TSX yet: a stream's priority, and streams that the host opens.
- A pairing link reaches the app through NSH's `UrlScheme.on("open")`, from the site and path its `nsh.json` lists under
  `"links"`.
- State that changes by itself (joined hosts, presence, paths) is a signal kept in Rust, which TSX reads as an accessor.
- Events follow NSH's form: `on(event, listener)` returns a function that stops listening.
- Rust `async fn`s are promises in TSX, and NSH generates the TypeScript declarations from the Rust signatures.
- A host reaches a device only while it is connected. Reaching one that isn't is push, which is the app's own.

## What an app shows

Neither package has screens ([0020](../decisions/0020-two-packages-no-screens.md)): each app writes its own, in its own
look and words. What every one of them has to do, whatever it looks like:

| Screen         | What it has to do                                                                                                                                                                   |
| -------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Joining a host | Ask before joining, by link as by code, and whether the link was pasted or opened the app. The answer that declines is the one a stray key gives. A second link waits for the first |
| Joined hosts   | Show each as "App · Computer name" where a person could mix up apps, with its presence, and let the person forget it                                                                |
| Status         | Say online or offline, and direct or relayed                                                                                                                                        |
| Inviting       | On a host with a screen: the QR code, the link to copy, and a short code when the person asks for one                                                                               |
| Devices        | On a host, and on devices once the [control protocol](connections.md#protocols) has management requests: list, rename, revoke                                                       |

The [sample client](../../examples/client/README.md) does the client's part, to copy from.

## Installing

- An NSH app: `nsh add github:appxshell/link`, and `nsh add xshell-link` once it is on crates.io. While developing link,
  `nsh add --path`. The app's code stays TSX, but its development machines and CI need the Rust toolchain.
- A Rust program: `xshell-link-sdk` from this repository by Git, later from crates.io.
- An app that needs link on only some platforms names them in its own `nsh.json` `"targets"` and gives the others a
  stand-in with `"resolve"."alias"`.
