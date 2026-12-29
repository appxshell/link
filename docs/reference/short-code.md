# Short code and protocol

What passes between a host, the discovery service and a device when a person types a short code. An embedding app needs
none of this: [Host](host.md) makes codes and [Client](client.md) finds hosts by them. It is for work on link itself,
and for whoever runs a discovery service. The reasons are in [Short code](../design/short-code.md).

## The code

Twelve digits, `0` to `9`, drawn at random: `4821 5932 0718`. The first four name the place, the last eight are the
secret. It is shown in groups of four; a reader drops spaces, line breaks and hyphens, and takes nothing else.

It belongs to an [invitation](host.md#invitation), which lasts ten minutes at most when it has a code.

## The place

A place is an Ed25519 key that anyone can derive. Its seed is BLAKE3 in key derivation mode, with the context
`link.xshell 2026-12-29 short code place`, over 12 bytes:

| Bytes | What                                                                               |
| ----- | ---------------------------------------------------------------------------------- |
| 4     | The first four digits, as ASCII                                                    |
| 8     | The hour: seconds since 1970 divided by 3600, rounded down, as a big-endian number |

The host's record there is a [pkarr](https://pkarr.org) packet signed with that key. It has two TXT records named
`_link`:

| Text              | What                                                            |
| ----------------- | --------------------------------------------------------------- |
| `id=<identity>`   | The identity the host made for this code, 64 hexadecimal digits |
| `relay=<address>` | The relay that identity is on                                   |

The discovery service is any server with these two requests of [pkarr relays](https://pkarr.org/relays), below the web
address the app gives. Both sides use the same one.

| Request            | Answer                                                                                                             |
| ------------------ | ------------------------------------------------------------------------------------------------------------------ |
| `PUT /pkarr/<key>` | 2xx: stored, or an equal or later record kept. 429: too many, and the host asks again after 4 seconds, three times |
| `GET /pkarr/<key>` | 200 with the record, or 404 when there is none                                                                     |

1. The host draws a code and looks at its place in this hour, the last and the next. If there is a record at any, it
   draws another code.
2. It stores its record at this hour's place and reads it back. If another is there, it draws another code. After eight
   draws it gives up.
3. The device looks at the same three places by its own clock, and tries each record that it finds, this hour's first.

Nobody takes the record away when the code ends. By then it names an identity that is gone.

## The protocol

ALPN `xshell/link/code/1`, on the identity in the record, which can be reached over its relay alone. The device opens
one two-way stream. Each message is one line of JSON.

| Step | From   | Message                                              | What                                                                   |
| ---- | ------ | ---------------------------------------------------- | ---------------------------------------------------------------------- |
| 1    | Device | `{"opening":"41…"}`                                  | Its SPAKE2 message, 33 bytes in hexadecimal                            |
| 2    | Host   | `{"opening":"42…"}`                                  | The host's                                                             |
| 3    | Device | `{"proof":"…"}`                                      | The device's proof, 32 bytes in hexadecimal                            |
| 4    | Host   | `{"proven":{"proof":"…","host":"Home computer"}}`    | The host's proof, and its name                                         |
| 5    | Device | `{"join":{"name":"Aning's phone","platform":"ios"}}` | After the person's yes. The fields are [the roster's](host.md#device)  |
| 6    | Host   | `{"paired":{"address":"endpoint…"}}`                 | The device is on the roster of the host with this identity and address |

`address` is an `EndpointTicket` of [iroh-tickets](https://docs.rs/iroh-tickets) 1 as text. The device then closes the
connection. Everything else needs a new one, to the host's own identity.

**The PAKE** is SPAKE2 on Ed25519, as the crate [`spake2`](https://docs.rs/spake2) 0.4 and python-spake2 do it. The
password is the eight digits as ASCII. Side A is the device, side B the host, each named by the 32 bytes of its identity
on this connection.

**A proof** is BLAKE3 keyed with the PAKE's key, over `device` or `host`, for the side whose proof it is, then the
device's identity, the host's, the device's opening and the host's, all as bytes.

In place of step 4 or 6 the host may say `{"refused":"…"}`:

| `refused` | In place of | Why                                                                                         |
| --------- | ----------- | ------------------------------------------------------------------------------------------- |
| `wrong`   | 4           | The proof is wrong: another code, or somebody in between                                    |
| `void`    | 4           | This was the third wrong proof, or there were three before. The right code doesn't help now |
| `used`    | 4 or 6      | Another device has used the invitation, by the code or by the link                          |
| `expired` | 4 or 6      | Its time was up                                                                             |
| `unknown` | 4 or 6      | It was cancelled                                                                            |
| `name`    | 6           | The device's name breaks the rules                                                          |
| `failed`  | 6           | The host couldn't save its roster                                                           |

- **Only a wrong proof counts as a try.** A device that leaves before step 3, or whose opening is damaged, has learnt
  nothing. Tries are counted one at a time, however many connections there are.
- **Nothing is used up before step 5.** A device that closes the connection instead, because the person said no, leaves
  the invitation open. After a refusal in place of step 6 the device may say step 5 again.
- **Asking again is safe.** The device that used the invitation gets `paired` again for as long as the code lasts, in
  case the first answer was lost. That is why the host stays there until then.
- **Limits.** A line has at most 4096 bytes. Each side waits 10 seconds for steps 1 to 4 together, and the device for
  step 6. The host waits for step 5 until the invitation ends, and then closes the connection with the code
  `0x6c696e02`.
- Fields a reader doesn't know are ignored. A `refused` it doesn't know is a refusal all the same.
