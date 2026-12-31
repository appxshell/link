# Management protocol

How a device manages its host: lists the host's devices, invites another, renames and revokes. An embedding app needs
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
| `{ "invite": { "seconds": 300, "code": false } }`  | `{ "invited": … }`, and then [what becomes of it](#an-invitation)                             |
| `{ "rename": { "device": "3b6a…", "name": "…" } }` | `"renamed"`                                                                                   |
| `{ "revoke": { "device": "3b6a…" } }`              | `{ "revoked": … }`, with the device as the roster had it                                      |

A device is as in [`roster.json`](host.md#rosterjson). In the list it also has `online`: `null`, or
`{ "path": "direct", "round_trip": 12 }`, with `"relayed"` as the other path and the round trip in milliseconds.

A device may revoke itself. The host then answers first, waits until the device has closed the stream, 2 seconds at
most, and closes its connections after that.

## An invitation

```json
{ "invited": { "link": "https://…", "code": "4821 5932 0718", "local_only": false, "seconds": 299 } }
```

`code` is `null` when none was asked for. `seconds` is how long it lasts from now, since the two clocks may differ.

The host holds the invitation, and the stream stays open until it is over:

| Line                  | From   | Meaning                                                                                             |
| --------------------- | ------ | --------------------------------------------------------------------------------------------------- |
| `"code_voided"`       | Host   | The code was tried too often. The link still works                                                  |
| `{ "paired": … }`     | Host   | This device has paired with it                                                                      |
| The end of the stream | Host   | It is over. Without a `paired` before, it ended unused                                              |
| `"cancel"`            | Device | End it now                                                                                          |
| The end of the stream | Device | The device wants to hear no more. The invitation stays good, as it does when the connection is lost |

## Refusals

`{ "refused": "not_allowed" }` in place of an answer. Nothing has changed then.

| `refused`                                                            | Why                                                                         |
| -------------------------------------------------------------------- | --------------------------------------------------------------------------- |
| `not_allowed`                                                        | The host's [`management`](host.md#hostconfig) doesn't let this device do it |
| `unknown_device`                                                     | No device on the roster has this identity                                   |
| `invalid_name`                                                       | The name is empty, longer than 64 characters, or has a control character    |
| `no_discovery`, `no_relay`, `discovery_unreachable`, `no_free_place` | There is no short code, as in [`CodeError`](host.md#codeerror)              |
| `failed`                                                             | The host couldn't do it. Its log says why                                   |
| `not_understood`                                                     | The host doesn't know the request, which comes from a newer version         |

A device takes a reason it doesn't know for `not_understood`. Fields that a reader doesn't know are ignored.
