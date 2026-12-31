# 0021 An NSH app can be a host, and reads state rather than events

2026-12-31. Accepted. Changes how [0012](0012-app-data-stays-with-the-host.md) has an app hear of a revoked device, and
gives the callback of [0011](0011-any-paired-device-manages.md) its form.

## Context

`xshell-link` could only be a client, so a desktop NSH app that wanted to be reached needed a Rust program beside it. A
host also couldn't show which devices are online, nor learn that another device had changed its roster.

## Decision

- `xshell-link` has a module for each role: `Link` for the client, `LinkHost` for the host.
- A host tells its app that something changed, and the app reads what is so now: devices, and whether each is online.
  There are no events for paired, revoked, connected or a changed path.
- A device manages a host over a protocol of its own, `xshell/link/manage/1`, not over the control protocol.
- The host says who may: every paired device, nobody, or whom its callback lets.

## Why

Two modules keep apart what one would blur: `Link.hosts()` are the hosts joined, `LinkHost.devices()` those that joined
this one. They are also the two types of the Rust package.

An app must compare its own data with the device list on every start anyway, since a device may have been revoked while
the app was closed. With state that is all it needs, and an event can't be lost or come out of order. Clients work like
this already.

An older host reads one stream on the control protocol and would leave a management request unanswered. It refuses a
protocol it doesn't know at once.

The price: an app that wants to say "Phone has joined" at the moment it happens waits on the invitation, or compares two
lists.

## Turned down

- `Link.host(…)` beside `Link.start(…)`: two roles in one module, with names that differ by one letter.
- A stream event, `on("stream")`: streams that come before anyone listens need a place to wait, and an app that is slow
  can't hold the device back.
