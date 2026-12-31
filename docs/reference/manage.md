# Management protocol

How a device manages its host: lists the host's devices, renames and revokes. An embedding app needs
none of this: a [client](client.md#managing-a-host) asks and a [host](host.md#hostconfig) answers by itself. It is for whoever
works on link itself. The reasons are in [Identity and pairing](../design/identity-and-pairing.md#managing-devices).

## The protocol

ALPN `xshell/link/manage/1`. The host checks [its roster](host.md#who-gets-in) before anything else, and closes the
connection of any other identity with `NOT_PAIRED` before it reads a request. An older host doesn't know the ALPN, and the
connection fails.

Each request goes on a two-way stream of its own, and all of a device's streams share one connection. Both sides say one
JSON value a line, of at most 4096 bytes with the line end. The device begins:

| Request                                            | Answer                                                                                        |
| -------------------------------------------------- | --------------------------------------------------------------------------------------------- |
| `"devices"`                                        | `{ "device": … }` for each device on the roster. The end of the stream is the end of the list |
| `{ "rename": { "device": "3b6a…", "name": "…" } }` | `"renamed"`                                                                                   |
| `{ "revoke": { "device": "3b6a…" } }`              | `{ "revoked": … }`, with the device as the roster had it                                      |

A device is as in [`roster.json`](host.md#rosterjson). In the list it also has `online`: `null`, or
`{ "path": "direct", "round_trip": 12 }`, with `"relayed"` as the other path and the round trip in milliseconds.

A device may revoke itself. The host then answers first, waits until the device has closed the stream, 2 seconds at
most, and closes its connections after that.

## Refusals

`{ "refused": "not_allowed" }` in place of an answer. Nothing has changed then.

| `refused`        | Why                                                                         |
| ---------------- | --------------------------------------------------------------------------- |
| `not_allowed`    | The host's [`management`](host.md#hostconfig) doesn't let this device do it |
| `unknown_device` | No device on the roster has this identity                                   |
| `invalid_name`   | The name is empty, longer than 64 characters, or has a control character    |
| `failed`         | The host couldn't do it. Its log says why                                   |
| `not_understood` | The host doesn't know the request, which comes from a newer version         |

A device takes a reason it doesn't know for `not_understood`. Fields that a reader doesn't know are ignored.
