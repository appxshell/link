# 0001 link is a package inside apps, not a program

2026-12-19. Accepted.

## Context

The first plan had a standalone program on each computer, `link-node`, that stayed online, forwarded connections to
local services, and could carry a relay for people hosting their own.

## Decision

link ships only packages. The app's own always-on program embeds link and plays host; link's part of an app has no
life of its own. There is no relay inside a host: hosting your own means deploying a relay.

## Why

link exists to serve the apps built on it. Inside the app's process, a device's identity goes straight to the code that
needs it, with no local socket for another program to imitate, and people install one thing instead of two.

It costs something: when the app's program isn't running, the host is offline and nothing answers for it; each app
pairs separately ([0004](0004-roster-per-host.md)).

## Turned down

- A standalone `link-node`: another program to install, update and keep running, and a second way in to guard.
- A relay inside the host: without a program of link's own, nothing sensible to carry it.
