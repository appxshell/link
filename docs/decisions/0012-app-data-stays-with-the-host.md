# 0012 App data about a device stays with the app

2026-12-21, roster fields settled 2026-12-22. Accepted.

## Context

Apps keep things per device, such as permissions and push tokens. The roster is an obvious place for them.

## Decision

The roster holds identity, name, platform, when the device joined and when it was last online. Everything else is
stored by the embedding app, keyed by the device's identity. When a device is revoked, `link-core` tells the app, with
its identity and name, and on start the app compares its data with the device list.

## Why

link stays the same for every app and never holds data it doesn't understand. The event covers the ordinary case, and
the comparison on start covers a revocation the app missed because it was stopped.

## Turned down

- A free-form field on each device: a second store for every app, whose format link would carry through every upgrade.
