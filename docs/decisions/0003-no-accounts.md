# 0003 No accounts

2026-12-18. Accepted.

## Context

Devices have to recognise each other, and a public relay would be easier to protect if it knew who was calling.

## Decision

There is no account system. A device is its public key, and trust comes from pairing.

## Why

iroh already dials by public key. Accounts would need a service of ours that knows who has which devices, and would make
hosting your own depend on it.

The price: a lost device can't be recovered by signing in, only revoked and paired anew, and the relay can't tell its
callers apart ([0007](0007-one-open-relay.md)).

## Turned down

- Accounts, ours or a third party's: a service to run, personal data to keep, and an end to self-hosting on equal terms.
