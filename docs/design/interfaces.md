# Interfaces

What an embedding app calls. What is built is in `docs/reference/`, which is then the one source. What is marked
**planned** is settled here and built in the order that [its spec](../specs/2026-12-31-apps-as-hosts.md) gives.

Both packages have both roles, under the same names. To exchange data an app uses HTTP: requests, statuses, headers and
bodies that stream. A protocol of its own runs on streams below that: a Rust program gets iroh's own connections, an NSH
app gets streams, since TSX can't hold a connection.

| Role   | Rust, `xshell-link-sdk` | TSX, `xshell-link` |
| ------ | ----------------------- | ------------------ |
| Client | `Client`                | `Link`             |
| Host   | `Host`                  | `LinkHost`         |

Two rules hold for all of it:

- **State, not events.** What changes by itself (joined hosts, devices, presence) is read as it is now, and a signal says
  that it has changed. Nobody can miss an event that way: an app that was closed when a device was revoked compares the
  list on its next start, with the same code ([0021](../decisions/0021-hosts-in-apps.md)).
- **Bytes are pulled.** A body, `accept` and `read` give the next piece when they are asked, so an app that is slow holds
  the other side back, and the end and the errors come where the bytes do.

## Host

| What it does                            | Rust                                                              | TSX                                                                  |
| --------------------------------------- | ----------------------------------------------------------------- | -------------------------------------------------------------------- |
| Start, stop, identity                   | `Host::start(config)`, `stop()`, `id()`                           | `start(options)`, `stop()`, `id()`                                   |
| Invite a device                         | `invite(lifetime)`, `invite_with_code(lifetime)`                  | `invite({ minutes?, code? })`                                        |
| Devices on the roster                   | `devices()`; `presence(id)`                                       | `devices()`, an accessor, each device with its presence              |
| Hear that these changed                 | `changes()`                                                       | The accessor does it                                                 |
| Rename, revoke                          | `rename(id, name)`, `revoke(id)`                                  | `rename(id, name)`, `revoke(id)`                                     |
| Answer requests                         | `serve(service)`: any `tower` service, such as an axum `Router`   | `serve((request, device) => Response)`                               |
| Take streams of the app's own protocols | `accept()`: a device and its connection                           | `accept()`: a device, the protocol and one stream                    |
| Who may manage remotely                 | `HostConfig::management` **planned**: everyone, nobody, or ask me | `managedByDevices` **planned**: `true` unless the app says otherwise |

```ts
import { LinkHost } from "xshell-link";

await LinkHost.start({
  name: "Aning's Mac",
  relays: ["https://relay.example.com"], // none: only devices that reach this computer directly
  discovery: "https://dns.example.com", // none: no short codes
  pairingPage: "https://my-app.example.com/pair", // none: an invitation is text to paste
  announceLocally: true, // the default
  managedByDevices: true, // the default; planned
});

const invitation = await LinkHost.invite({ minutes: 5, code: true });
invitation.link; // for the QR code and to copy
invitation.code; // "4821 5932 0718", or null
invitation.expires;
invitation.localOnly; // no relay was reached
const device = await invitation.paired(); // null when it ended unused
await invitation.codeVoided(); // true after three wrong codes; the link still works
invitation.cancel();

await LinkHost.serve(async (request, device) => {
  const { pathname } = new URL(request.url);
  if (pathname === "/tasks") return Response.json(await tasksFor(device.id));
  return new Response(null, { status: 404 });
});
```

- `Request` and `Response` are NSH's own, as with `fetch`. A body can be a `ReadableStream`, which is how a host goes on
  telling a device something.
- A request says which device sent it: `device` in TSX, a `Device` among the request's extensions in Rust. No header does,
  since a device could write one.
- `protocols` in the options names protocols of the app's own, for `accept`. An app that only serves requests has none.
- Requests before `serve` is called get status 503.
- A device's presence is `online`, with the path and the round trip, or `offline`. The host knows it from the control
  connection that every client keeps, and by the same silence as the client does.
- What an app keeps for a device it deletes when the device is no longer in `devices()`, at its start and on every change.
- An app that plays both roles has a key and a folder for each, and is two devices, as [Connections](connections.md#protocols)
  says.
- A host is there while its app runs. That suits computers. A phone's app is one only while it is on the screen
  ([Platforms](connections.md#platforms)); a host that is always on is a Rust program.

## Client

| What it does                        | Rust                                                                                 | TSX                                                                              |
| ----------------------------------- | ------------------------------------------------------------------------------------ | -------------------------------------------------------------------------------- |
| Start, stop, identity               | `Client::start(config)`, `stop()`, `id()`                                            | `start(options)`, `stop()`, `id()`                                               |
| Join a host                         | `pair(link)`, `find(code)` then `join()`                                             | `pair(link)`, `find(code)` then `join()`                                         |
| Joined hosts, and changes           | `hosts()`, `presence(host)`, `changes()`                                             | `hosts()`, an accessor, each host with its presence                              |
| Send a request                      | `fetch(host, request)`                                                               | `fetch(host, path, init)`                                                        |
| Speak a protocol of the app's own   | `open`, `connect`                                                                    | `open`                                                                           |
| Leave a host                        | `forget(host)`                                                                       | `forget(host)`                                                                   |
| Manage a host's devices **planned** | `devices_of(host)`, `invite_to(host, …)`, `rename_on(host, …)`, `revoke_on(host, …)` | `devicesOf(host)`, `inviteTo(host, …)`, `renameOn(host, …)`, `revokeOn(host, …)` |

- `Link.fetch` takes what `fetch` takes, with a joined host and a path in place of the address, and resolves with a
  `Response`. It throws an error with an `ERR_LINK_*` code when the host can't be reached or doesn't trust this device; what
  the app's host says, a refusal included, is a status.
- `devicesOf` reads the list once; a screen that shows it reads again after a change of its own or when it opens.
- `inviteTo` gives the same `Invitation` as a host's own `invite`. It stays good when the device that asked for it goes
  offline, as one does whose value is dropped.
- A device may revoke itself, which is how it leaves a host's roster before it forgets the host. `id()` tells a screen
  which of the devices is this one.
- A host that doesn't let devices manage it refuses with an error of its own, `ERR_LINK_NOT_ALLOWED`.

## Not planned

- **An iroh connection, or a stream's priority, in TSX.** `open` and `fetch` do without.
- **Streams that a host opens to an NSH app.** The app sends a request, and the host goes on writing the answer's body. Rust has
  them, through iroh's connection.
- **Reaching a device that isn't connected.** That is push, which is the app's own.
- **A callback in TSX that decides who may manage.** Rust has it; TSX gets it when an app has rules of its own.

A pairing link reaches an app through NSH's `UrlScheme.on("open")`, from the site and path its `nsh.json` lists under
`"links"`. NSH makes the TypeScript declarations from the Rust signatures.

## What an app shows

Neither package has screens ([0020](../decisions/0020-two-packages-no-screens.md)): each app writes its own, in its own
look and words. What every one of them has to do, whatever it looks like:

| Screen         | What it has to do                                                                                                                                                                   |
| -------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Joining a host | Ask before joining, by link as by code, and whether the link was pasted or opened the app. The answer that declines is the one a stray key gives. A second link waits for the first |
| Joined hosts   | Show each as "App · Computer name" where a person could mix up apps, with its presence, and let the person forget it                                                                |
| Status         | Say online or offline, and direct or relayed                                                                                                                                        |
| Inviting       | On a host with a screen: the QR code, the link to copy, and a short code when the person asks for one                                                                               |
| Devices        | On a host, and on a device that manages one: list with presence, rename, revoke. Say which device is this one, and ask before revoking                                              |

The [sample client](../../examples/client/README.md) does both parts, but for the QR code and the short code, to copy from.

## Installing

- An NSH app: `nsh add github:appxshell/link`, and `nsh add xshell-link` once it is on crates.io. While developing link,
  `nsh add --path`. The app's code stays TSX, but its development machines and CI need the Rust toolchain.
- A Rust program: `xshell-link-sdk` from this repository by Git, later from crates.io.
- An app that needs link on only some platforms names them in its own `nsh.json` `"targets"` and gives the others a
  stand-in with `"resolve"."alias"`.
