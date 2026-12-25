# Interfaces

What an embedding app calls. These are drafts: names and types are settled in `docs/reference/`, which is written
before each interface's code and is then the one source.

Rust and TSX offer the same shape: start a role, pair, then requests and streams that carry a device.

## Host, in Rust

What `link-core` gives a program that plays host. Its identity and roster exist, and are described in the
[reference](../reference/host.md); the rest is a draft.

| Group             | What it does                                                                                                                                                                                     |
| ----------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| Start and stop    | Start with a key store, a state folder, a relay list, the ALPNs to accept and the address of the app's pairing page, if it has one. Stopping says goodbye to connected devices, then disconnects |
| Invitations       | Make one: the pairing link (the ticket alone without a pairing page), which is also the QR code's content, and when it expires; from M1 the short code. Cancel one                               |
| Devices           | List, rename, revoke: built, in the [reference](../reference/host.md). Revoking also ends the device's connections, once there are any                                                           |
| Events            | Paired, revoked, connected, disconnected, path changed between direct and relayed. Each carries the device's identity                                                                            |
| Streams           | Accept and open two-way and one-way streams, each with the device at the other end. They are iroh's own stream types, so a host can set priority and stop or reset one                           |
| Paths             | For one device: direct or relayed now, and the round-trip time                                                                                                                                   |
| Management policy | An optional callback, asked before a paired device's request to invite, rename or revoke is carried out. Without it, all are allowed                                                             |

Management requests from paired devices are handled inside `link-core`; a host implements nothing for them. A host's own
command line goes through the running host to use these, and never edits the roster file.

## Client, in Rust

The mirror image: start with a key store, state folder and relay list; join a host with a pairing link or ticket, and
from M1 with a short code; list joined hosts with their presence and path; send a request; open and accept streams;
forget a host.

## TSX

```ts
import { Link } from "xshell-link";

// As a client: the app people see
await Link.start(); // read or make the key, start the endpoint
await Link.pair(link); // join a host, once the person agrees: a link that opened the app, or one they pasted
const hosts = Link.hosts; // an accessor: joined hosts, online or not, direct or relayed
const reply = await Link.request(hostId, "xshell/dsh/1", bytes); // one request
const stream = await Link.open(hostId, "xshell/dsh/1"); // a two-way stream: stream.send(…), stream.on("data", …)

// As a host: an always-on NSH program
await Link.host({ alpns: ["xshell/dsh/1"], pairingPage: "https://dsh.xshell.app/pair" });
Link.on("stream", (stream, device) => {}); // device.id and device.name come from the roster
Link.on("revoked", (device) => {}); // delete what the app kept for this device
const invitation = await Link.invite(); // the pairing link, for the QR code and to copy, and when it expires
```

- `hostId` is the host's identity; people see its name.
- A pairing link reaches the app through NSH's `UrlScheme.on("open")`, from the site and path its `nsh.json` lists under
  `"links"`.
- State that changes by itself (joined hosts, presence, paths) is a signal kept in Rust, which TSX reads as an accessor.
- Events follow NSH's form: `on(event, listener)` returns a function that stops listening.
- Rust `async fn`s are promises in TSX, and NSH generates the TypeScript declarations from the Rust signatures.
- A host reaches a device only while it is connected. Reaching one that isn't is push, which is the app's own.

## Connection UI

Exported from `xshell-link/ui`, built from ui.xshell's components and following its themes
([0008](../decisions/0008-connection-ui-in-xshell-link.md)):

| Component      | What it shows                                                                                                                                                |
| -------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `<PairDevice>` | On a host's side, the QR code and the link to copy; on a client's side, a field to paste it and the question before joining. From M1, the short code on both |
| `<HostList>`   | Joined hosts as "App · Computer name" with their presence, and each host's devices to manage                                                                 |
| `<LinkStatus>` | Online or offline, direct or relayed                                                                                                                         |

An app embeds these rather than writing pairing itself. A component ui.xshell lacks is added to ui.xshell first.

## Installing

- An NSH app: `nsh add github:appxshell/link`, and `nsh add xshell-link` once it is on crates.io. While developing link,
  `nsh add --path`. The app's code stays TSX, but its development machines and CI need the Rust toolchain.
- A Rust program: `link-core` from this repository by Git, later from crates.io.
- An app that needs link on only some platforms names them in its own `nsh.json` `"targets"` and gives the others a
  stand-in with `"resolve"."alias"`.
