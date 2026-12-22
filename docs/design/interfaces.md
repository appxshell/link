# Interfaces

What an embedding app calls. These are drafts: names and types are settled in `docs/reference/`, which is written
before each interface's code and is then the one source.

Rust and TSX offer the same shape: start a role, pair, then requests and streams that carry a device.

## Host, in Rust

What `link-core` gives a program that plays host:

| Group             | What it does                                                                                                                                                           |
| ----------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Start and stop    | Start with a key store, a state folder, a relay list and the ALPNs to accept. Stopping says goodbye to connected devices, then disconnects                             |
| Invitations       | Make one: the QR code's content, the six-digit short code and when it expires. Cancel one                                                                              |
| Devices           | List (identity, name, platform, joined, last online), rename, revoke                                                                                                   |
| Events            | Paired, revoked, connected, disconnected, path changed between direct and relayed. Each carries the device's identity                                                  |
| Streams           | Accept and open two-way and one-way streams, each with the device at the other end. They are iroh's own stream types, so a host can set priority and stop or reset one |
| Paths             | For one device: direct or relayed now, and the round-trip time                                                                                                         |
| Management policy | An optional callback, asked before a paired device's request to invite, rename or revoke is carried out. Without it, all are allowed                                   |

Management requests from paired devices are handled inside `link-core`; a host implements nothing for them. A host's own
command line goes through the running host to use these, and never edits the roster file.

## Client, in Rust

The mirror image: start with a key store, state folder and relay list; join a host with a ticket or short code; list
joined hosts with their presence and path; send a request; open and accept streams; forget a host.

## TSX

```ts
import { Link } from "xshell-link";

// As a client: the app people see
await Link.start(); // read or make the key, start the endpoint
await Link.pair(ticketFromQr); // join a host
const hosts = Link.hosts; // an accessor: joined hosts, online or not, direct or relayed
const reply = await Link.request(hostId, "xshell/dsh/1", bytes); // one request
const stream = await Link.open(hostId, "xshell/dsh/1"); // a two-way stream: stream.send(…), stream.on("data", …)

// As a host: an always-on NSH program
await Link.host({ alpns: ["xshell/dsh/1"] });
Link.on("stream", (stream, device) => {}); // device.id and device.name come from the roster
Link.on("revoked", (device) => {}); // delete what the app kept for this device
const invitation = await Link.invite(); // the QR code's content, the short code, when it expires
```

- `hostId` is the host's identity; people see its name.
- State that changes by itself (joined hosts, presence, paths) is a signal kept in Rust, which TSX reads as an accessor.
- Events follow NSH's form: `on(event, listener)` returns a function that stops listening.
- Rust `async fn`s are promises in TSX, and NSH generates the TypeScript declarations from the Rust signatures.
- A host reaches a device only while it is connected. Reaching one that isn't is push, which is the app's own.

## Connection UI

Exported from `xshell-link/ui`, built from ui.xshell's components and following its themes
([0008](../decisions/0008-connection-ui-in-xshell-link.md)):

| Component      | What it shows                                                                                |
| -------------- | -------------------------------------------------------------------------------------------- |
| `<PairDevice>` | On a host's side, the QR code and short code; on a client's side, scanning or typing one     |
| `<HostList>`   | Joined hosts as "App · Computer name" with their presence, and each host's devices to manage |
| `<LinkStatus>` | Online or offline, direct or relayed                                                         |

An app embeds these rather than writing pairing itself. A component ui.xshell lacks is added to ui.xshell first.

## Installing

- An NSH app: `nsh add github:appxshell/link`, and `nsh add xshell-link` once it is on crates.io. While developing link,
  `nsh add --path`. The app's code stays TSX, but its development machines and CI need the Rust toolchain.
- A Rust program: `link-core` from this repository by Git, later from crates.io.
- An app that needs link on only some platforms names them in its own `nsh.json` `"targets"` and gives the others a
  stand-in with `"resolve"."alias"`.
