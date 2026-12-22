# 0011 Any paired device can manage devices

2026-12-22. Accepted.

## Context

A headless host is managed from paired devices, so it must be said which of them may invite, rename and revoke.

## Decision

In the first version, all of them. `link-core` asks a callback before carrying out each request, and an app can refuse by
its own rules.

## Why

It needs no roles before anyone has asked for them, and the callback leaves room for them.

The price: whoever holds an unlocked paired phone can manage devices too, so a lost phone should be revoked soon from
another device.

## Turned down

- An owner role: which device is the owner, and what happens when that one is lost, would need answers now.
- Management only on the host itself: impossible to use on a headless host.
