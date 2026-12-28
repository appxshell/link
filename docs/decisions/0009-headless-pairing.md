# 0009 Pairing with a host that has no screen

2026-12-21. Accepted.

## Context

A server on headless Linux or in Docker has only a terminal, sometimes only its log.

## Decision

A headless host prints a pairing QR code and a six-digit short code. The short code is checked with a PAKE and voided
after a few wrong tries. Everything after pairing (listing, renaming, revoking) is done in the interface of a paired
device.

## Why

Both pairing and management have to work without the host having an interface. Six digits are easy to type and easy to
guess, so the code must never be sent or tested offline; a PAKE gives an attacker one guess per try.

## Turned down

- A longer code sent as it is: tedious to type, and still open to whoever sits in between.
- A web page served by the host for management: a port to open and guard.

## Settled later

On 2026-12-24: how a device that has only the short code finds the host, which moves the short code to M1
([0017](0017-short-code-through-discovery.md)). Until then a headless host prints a link beside the QR code
([0016](0016-pairing-link.md)).

On 2026-12-29: the short code has twelve digits, and a host gives one only when asked
([0019](0019-twelve-digit-short-code.md)).
