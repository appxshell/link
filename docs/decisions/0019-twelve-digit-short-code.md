# 0019 A short code has twelve digits, and names a place that changes every hour

2026-12-29. Superseded by [0023](0023-one-pairing-code.md). Settles what [0017](0017-short-code-through-discovery.md) left to M1, and changes the six digits of
[0009](0009-headless-pairing.md).

## Context

A device that has only a short code finds the host through the discovery service. Anyone can read that service, and
write to any place whose key they can derive. Reading all 10,000 places took a third of a second from one address, on one
machine.

## Decision

- Twelve digits: four say where to look, eight are the secret that a PAKE proves. Three wrong tries void the code.
- The place's key is derived from the four digits and the hour.
- The record there holds a temporary identity on a relay, never the host's own identity or address.
- A code is made only when asked for, not with every link.
- Our discovery service runs on the relay's server, with an IPv4 address of its own.

A page of the design said how it works, until [0023](0023-one-pairing-code.md).

## Why

- Whoever watches the places can use every code's three tries. Eight secret digits leave one chance in 33 million, six
  one in 333,000, for something that lets a device do whatever the host allows.
- The service keeps the record with the latest date, and the writer picks the date. Without the hour a stranger could
  take every place for good.
- Each code opens a second way in, so there is none that nobody wanted.
- Both programs want port 443. With a second address each keeps its own certificate, and there is no
  second server to run. No price has been checked.
- iroh tells whoever connects where it could be reached directly. A temporary identity on the relay alone gives a
  stranger nothing to keep.

The price: two more digits to type, a second endpoint on the host while a code is open, and a pairing that always goes
through a relay.

## Turned down

- A code with every link, as 0009 had a headless host do: saves a step, and opens a second way in each time.
- A server of its own for the discovery service: one keeps working when the other fails, for a second server to run.
- Ten digits, six of them secret: quicker to type, a hundred times easier to guess.
- The place's own key as the temporary identity, with no record: anyone can derive that key, so anyone could stand in the
  host's place at the relay.
- The host's own identity in the record: simpler by one endpoint, but shows everyone which hosts have a code open.
- A meeting service of our own, which could hand out places and count tries: it would close what
  still can be blocked, for a program to write, run and self-host.
- Letters and digits: shorter, but harder to read out and to type on a phone. The glossary says digits only.

## Tried and not tried

Tried on one machine with a throwaway program, `iroh-dns-server` 1.7.0 and a relay: the way through, a wrong code, a man
in the middle, a squatter's record. Not tried: real networks, a service under load, phones.
