# 0017 The short code comes in M1 and finds its host through the discovery service

2026-12-24. Superseded by [0023](0023-one-pairing-code.md). Settles what [0009](0009-headless-pairing.md) left open.

## Context

A PAKE proves that both sides know a short code, but the code doesn't say where the host is, and the first version has
no discovery service. A ticket says where the host is, and is far too long to type.

## Decision

M0 pairs with the pairing link alone, scanned or pasted ([0016](0016-pairing-link.md)). The short code comes in M1, when
the discovery service does: the host leaves its address there while the invitation lasts, and the device finds it with
the code. A host with no discovery service gives no short code.

## Why

It works wherever the host is, including a server in the cloud, which is where a host without a screen often runs. The
discovery service was already part of M1, so there is no further service to write, run or self-host. And M0 doesn't
wait for it.

The price: M0 has no code to type, and both devices must use the same discovery service, so someone who hosts their
own sets it on both.

## Turned down

- Finding the host by mDNS: no service needed, but only on the same network, and on iOS each embedding app must ask
  Apple for the multicast entitlement. mDNS is still planned for finding a paired host again.
- A meeting service of our own in M0: pairing by code from the start, for one more thing to write, run and self-host.
- No short code at all: nothing left for a device where the link can be neither scanned nor pasted.

## Not tried yet

That the discovery service can carry this is read from `iroh-dns-server`'s source, which stores any correctly signed
record. Because anyone can search it, the digits that say where to look can't also be the secret, so the code will be
longer than the six digits of 0009. M1 settles its length and format.

## Settled later

On 2026-12-29: twelve digits, eight of them secret ([0019](0019-twelve-digit-short-code.md)).
