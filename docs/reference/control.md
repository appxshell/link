# Control protocol

What a host and a device say to each other for link itself, beside the app's protocols. An embedding app needs none of
this: [Client](client.md) shows what comes of it. It is for whoever works on link itself. The reasons are in
[Connections](../design/connections.md#presence).

## The protocol

ALPN `xshell/link/ctl/1`. The host checks [its roster](host.md#who-gets-in) before anything else, as on every ALPN but
the pairing one, and closes the connection of any other identity with `NOT_PAIRED`.

A device keeps one such connection to each host it has joined, from its start to its end. It opens one two-way stream on
it. On that stream each side says one JSON object a line, of at most 4096 bytes with the line end:

| Line                                            | Who says it | Meaning                                                                         |
| ----------------------------------------------- | ----------- | ------------------------------------------------------------------------------- |
| `{ "ping": 7 }`                                 | The device  | Are you there? The number tells one ping from another                           |
| `{ "pong": 7 }`                                 | The host    | Yes. The number is the ping's. The host answers each, in turn                   |
| `{ "address": { "relays": [], "direct": [] } }` | The host    | Where devices find it from now on, below. Said first, and again on every change |

`address` holds two lists:

```json
{
  "address": {
    "relays": ["https://relay.example.com/", "https://relay-sg.example.com/"],
    "direct": ["192.168.1.20:52117", "[2001:db8::20]:52117"]
  }
}
```

- `relays`: every relay the host may be at, now or [after a move](host.md#moving-to-another-relay), 8 at most, and not
  only the one it is at.
- `direct`: its own addresses, 24 at most.
- The device keeps them in its [`hosts.json`](client.md#hostsjson), in the place of those before. A list that is empty
  changes nothing: a host may be without a relay only for now, and an old address does no harm.

For all lines:

- Fields a reader doesn't know are ignored. A line that is no JSON object, or too long, ends the connection.
- A connection that ends is the goodbye. There is no message for it: a host that stops closes its connections, and that
  reaches its devices at once.

## Timing

The numbers are the device's own; a host only answers. They are first guesses, until
[M0a](../design/evidence.md#to-measure-in-m0a) measures them on real networks.

| What                                              | How long                                                        |
| ------------------------------------------------- | --------------------------------------------------------------- |
| Between one ping and the next                     | 4 seconds                                                       |
| The host says nothing, and counts as offline      | 12 seconds. A host that vanishes shows after 8 to 12            |
| The connection takes too long to be made          | 12 seconds                                                      |
| Between one try to find a lost host and the next  | 1 second, then twice as long each time, at most 10              |
| A lost host shows itself, on an app's connection  | The next try is at once                                         |
| The host has turned the device away (`NotPaired`) | No more tries, until the device has paired or connected with it |
