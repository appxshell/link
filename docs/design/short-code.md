# Short code

A few digits that pair two devices when a [pairing link](identity-and-pairing.md#pairing) can be neither scanned nor
pasted: a server's console, a computer with no way to get the link across. It is built for a host in Rust and for a
device in Rust or an NSH app; the service it needs isn't up yet. The exact formats and messages are in the
[reference](../reference/short-code.md). Why it is this way is in
[0017](../decisions/0017-short-code-through-discovery.md) and [0019](../decisions/0019-twelve-digit-short-code.md).

## What people see

1. On the host the person asks for a code; none is made with every link. The host shows `4821 5932 0718`, and how long
   it lasts. A host with no screen makes one when it is started or told to.
2. On the other device the person types it in the field that also takes a link. Spaces and hyphens don't matter.
3. The device shows the host's name and asks: "Join Home computer?" Only a yes pairs. With a link the question comes
   before there is a name to show; a code has proved itself by then, so the name can be trusted to be that host's.
4. Both say that they are paired.

| When                               | What the person is told                                                                         |
| ---------------------------------- | ----------------------------------------------------------------------------------------------- |
| Nothing is found                   | The code isn't valid. Check it, or make a new one; check that the device's clock is right       |
| The last eight digits are wrong    | It isn't the code the host shows. Check it, or make a new one if it is                          |
| Three wrong codes reached the host | On the host: this code was tried too often and no longer works. Make a new one, or use the link |
| The code was tried too often       | On the device: make a new one on the host, or use its link                                      |
| The host can't offer one           | Why: no discovery service is set, it can't be reached, or the host is on no relay               |

## The code

Twelve digits in three groups of four, drawn at random, zeros in front included.

| Digits     | Name           | What they do                                                                                             |
| ---------- | -------------- | -------------------------------------------------------------------------------------------------------- |
| First four | The **place**  | Where in the discovery service the host left word. Not secret: anyone can look in all 10,000 in a second |
| Last eight | The **secret** | Proved by both sides, never sent, never stored in the discovery service, not even in a hashed form       |

**Why eight secret digits.** A stranger who watches all places sees every code the moment it is made, and has the
host's three tries. That is one chance in 33 million for each code. With six it would be one in 333,000: once a year
somewhere, if a thousand codes were made every day and somebody sat watching. A paired device can do whatever its host
allows, so this is worth two digits.

**Why four for the place.** Each host needs a place of its own while its code is open. More digits wouldn't hide it.

A code belongs to an invitation like a link does: whichever is used first uses it up. An invitation with a code lasts
ten minutes at most, since people type a code at once.

## How it goes

```mermaid
sequenceDiagram
  participant D as Device (client)
  participant S as Discovery service
  participant H as Host
  H->>S: Is place 4821 free?
  H->>S: Leave word there: a temporary identity, on this relay
  H->>S: Is it mine that stands there?
  H-->>D: 4821 5932 0718, read and typed by the person
  D->>S: What is at place 4821?
  D->>H: Connect to the temporary identity, through the relay
  D->>H: PAKE, then proof of the secret
  H->>D: Proof of the secret, and the host's name
  D->>D: Ask the person whether to join
  D->>H: Name and platform
  H->>H: Add the device to the roster, use the invitation up
  H->>D: Paired: the host's own identity and address
```

### The place

- A place is a key pair that anyone can derive: from the four digits and the hour (Unix time divided by 3600), with
  BLAKE3 in key derivation mode. The host signs a record with it and stores it as devices store theirs: `PUT /pkarr`.
- The record is a TXT record with two things: a temporary identity, and the relay the host is on. No name, no app, no
  address, and nothing made from the secret.
- **The hour is in it because of squatters.** The service keeps the record with the latest date and lets the writer
  choose the date. Whoever writes to a place first and dates it a year ahead would hold it for good, and with 10,000
  writes nobody could make a code again. An hour later every place is a new key.
- The device looks in the hours before and after its own as well. That covers a code made just before the hour, and
  clocks that are off by less than one. So the host takes a place that is free in all three.
- **The host reads its record back.** The service answers "stored" even when it kept someone else's. If the record isn't
  the host's, it draws another code.
- The service drops a record after a week. By then it is long worthless: it names an identity that is gone.

### The temporary identity

The host makes it for one code and drops it when the code's time is over. It is a second iroh endpoint that speaks only
`xshell/link/code/1`. After the invitation is used it stays that long too, at most ten minutes: to tell another device
that types the code why it doesn't work, and to answer again the one that missed the answer.

- The places are open to all, so the record must not name the host: its identity would show who has a code open, and
  stay known.
- **It uses the relay alone** and never a direct path. iroh tells whoever connects which addresses it could be reached
  at directly, before any proof, so a stranger would learn the host's IP address.

### The proof

SPAKE2 turns the eight digits into a strong shared key when both sides have the same ones. Someone who listens learns
nothing to test offline, and someone who takes part tests one guess each time.

- Both device identities, as iroh proved them, go into the PAKE and into the proofs. A man in the middle has another
  identity on each side, so the two never agree even when the person typed the right code.
- The device proves first. The host counts a wrong proof, and after the third the code is void. A connection that ends
  without a proof gives a stranger nothing, and isn't counted.
- The rest runs on the same connection, whose ends are now known to each other: the name, the question, and what
  [`pair/1`](../reference/pairing.md#the-protocol) does. The host answers with its own identity and address, which the
  device keeps as after a link.
- The crate is [`spake2`](https://crates.io/crates/spake2) of RustCrypto, also used by magic-wormhole. Its authors say
  that it was never audited. The proofs around it are ours: BLAKE3, keyed with the PAKE's result.

## What it needs

- **A discovery service**: upstream `iroh-dns-server`, the same one that will help find a host again
  ([Relay](relay.md#discovery)). Only its HTTPS side, port 443, is used: `PUT` and `GET /pkarr`. So it needs neither
  port 53 nor a DNS delegation.
- Ours runs on the relay's server, with a second public IPv4 address, because both programs want port 443 (tried with
  two addresses on one machine).
- **Both sides on the same service**, set by the app, as `HostConfig` and `ClientConfig` say.
- **A relay the host is on**, and one that lets in an identity it has never seen: not one with an
  [allowlist](relay.md#running-it).
- What the service sees: the IP address of whoever makes or types a code, and when. Not the secret, nor the host's
  identity or name. The self-hosting guide and an app's privacy note must say so.

## What it can't stop

A stranger who watches all places can use up each code's three tries as soon as it is made, or write over the host's
record. One with many addresses can fill the places every hour (the service lets one address write once every 4
seconds). Then short codes don't work, and nobody gets in. The link doesn't depend on any of this and goes on working,
so it stays the first way to pair.

Whoever holds the place that a person types is who the device connects to, by the relay they name. They can't pair, but
they learn the device's identity and IP address. That takes someone who has written over the host's record, or a code
typed wrongly in its first four digits.

## What an app calls

| Where       | Interface                                                                                                                              |
| ----------- | -------------------------------------------------------------------------------------------------------------------------------------- |
| Host        | [`HostConfig::discovery`](../reference/host.md#hostconfig), `Host::invite_with_code`, `Invitation::code`                               |
| Client      | [`ClientConfig::discovery`](../reference/client.md#clientconfig), `Client::find`, `FoundHost::name` and `FoundHost::join`              |
| Sample host | `--discovery <URL>` and `--code`                                                                                                       |
| TSX         | [`discovery` in `Link.start`](../reference/link.md#clientoptions), `Link.find(code)`, `found.name`, `found.join()` and `found.leave()` |
| UI          | The app's. The [sample client](../../examples/client/README.md)'s field takes a code as well as a link                                 |

## Done when

Each is a test in `crates/link-core/tests/short_code.rs`; the first two are in `tests/sample_client.rs` too, on the
screen of the sample client. What is by hand waits for a phone and a server.

- [ ] A person **types** the code of a host on another network and **sees** its name, then "paired". _(automated over a
      relay and a discovery service in the test; by hand between a phone and a server)_
- [x] Nothing is on the roster before the yes, and a no leaves the code good. _(automated)_
- [x] The third wrong code voids it, and the right one is then refused. _(automated)_
- [x] The right code through a man in the middle fails. _(automated)_
- [x] A place that a stranger holds isn't used. _(automated)_
- [x] A stranger who connects without the code learns no address of the host. _(automated)_
- [x] The link pairs while the discovery service is down. _(automated)_
