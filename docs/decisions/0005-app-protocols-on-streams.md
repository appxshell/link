# 0005 Apps' own protocols run on link's streams

2026-12-19. Accepted.

## Context

The first idea was to forward HTTP to a local service, such as `dsh web`. DSH then chose to wrap dsh in a server with
an interface of its own.

## Decision

An app's protocol runs directly on link's streams, as requests or two-way streams. link carries the bytes and the
device's identity, and doesn't proxy HTTP. DSH's server embeds link and speaks DSH's protocol; link never touches
`dsh web`.

## Why

Requests and long-lived streams share one connection without holding each other up, a layer of proxying disappears, and
the host knows which device each stream belongs to. link stays the same for every app.

## Turned down

- Proxying HTTP to a local port: hides the device's identity from the service, and any local program could reach it.
- A message format set by link: every app would have to fit it.
