# Pairing link and protocol

What passes between a host and a device that pairs. An embedding app needs none of this: [Host](host.md) makes links and
[Client](client.md) uses them. It is for whoever writes a pairing page or works on link itself. The reasons are in
[Identity and pairing](../design/identity-and-pairing.md#pairing).

Pairing by [short code](short-code.md) has a protocol of its own.

## The link

```
https://my-app.example.com/pair#link1aebagbaf…
```

The app's pairing page, a `#`, and the ticket. Without a pairing page, the ticket alone. A reader takes what follows
the first `#`, or the whole text when there is none.

A browser doesn't send what follows the `#` to the site. The page can read it, as `location.hash`.

## The ticket

`link1`, then these bytes in base32 (RFC 4648, no padding, written in lower case):

| Bytes    | What                                                                                                                                                 |
| -------- | ---------------------------------------------------------------------------------------------------------------------------------------------------- |
| 16       | The invitation's secret, random                                                                                                                      |
| the rest | The host's identity and addresses, as the bytes of an `EndpointTicket` of [iroh-tickets](https://docs.rs/iroh-tickets) 1: relay URL and IP addresses |

The `1` is the format, and isn't a base32 digit. A format that old readers can't read takes the next number. It is
iroh's own form of a ticket, with a kind of link's.

## The protocol

ALPN `xshell/link/pair/1`, over a connection in which both sides have proved their identity.

1. The device opens a two-way stream, sends one JSON object and ends its side:

   ```json
   { "secret": "9f86d081884c7d659a2feaa0c55ad015", "name": "Aning's phone", "platform": "ios" }
   ```

   `secret` is the ticket's, in hexadecimal. `name` and `platform` are as [the roster](host.md#device) keeps them. The
   device's identity is the connection's, never a field.

2. The host answers on the same stream and ends its side, with one of:

   ```json
   { "paired": { "host": "Home computer" } }
   ```

   ```json
   { "refused": "used" }
   ```

3. The device closes the connection. Everything else needs a new one, which passes the roster check.

| `refused` | Why                                                                            |
| --------- | ------------------------------------------------------------------------------ |
| `used`    | Another device has used this invitation, or this one has and was revoked since |
| `expired` | Its time was up                                                                |
| `unknown` | The host has no such invitation. It forgets old ones an hour after they expire |
| `name`    | The device's name breaks the rules                                             |
| `failed`  | The host couldn't save its roster. The invitation is still good                |

- **The answer comes after the roster is saved.** A device told `paired` is on it.
- **Once, to the end.** While one device's request is being saved, a second one with the same secret is told `used`.
- **Asking again is safe.** The device that used an invitation gets `paired` again for the same secret, in case the
  first answer was lost.
- **Limits.** A message has at most 1024 bytes, and each side waits 10 seconds for the other's. Past either, the
  connection is closed with no answer.
- Fields a reader doesn't know are ignored. A `refused` it doesn't know is a refusal all the same.
