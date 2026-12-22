# 0004 One roster per host, one identity per app

2026-12-18, one identity per app added 2026-12-21. Accepted.

## Context

Someone may have several computers, several devices, and later several App X Shell apps on one computer.

## Decision

Each host keeps its own roster, and a device can be on many. Each app that embeds link has its own identity, so two apps
on one computer are two hosts, and a phone pairs with each. They are shown as "App · Computer name".

## Why

With no shared list there are no conflicts to merge, one compromised host exposes only its own devices, and one device
reaching many computers needs nothing special.

The price is pairing more than once on a computer with several apps. Apps of one family could later share an identity,
for example through a shared Keychain group; that waits until people find the repetition a burden.

## Turned down

- One list synced across hosts: needs conflict rules between hosts that are rarely online together.
- One identity per computer: needs a program or storage all apps share, which [0001](0001-package-not-program.md) rules
  out.
