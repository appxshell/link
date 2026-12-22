# 0015 iroh is used directly, with no wrapper around it

2026-12-22. Accepted.

## Context

The plan gives hosts iroh's own stream types. That leaves whether `link-core` should otherwise hide iroh behind a
transport interface of its own.

## Decision

It doesn't. Only the `connection` module creates endpoints, but iroh's stream types pass through to embedding programs,
and `link-core` re-exports the `iroh` it was built with. A new major version of iroh is a breaking release of link.

## Why

A seam needs two things that vary across it, and there is only iroh; tests can run real iroh endpoints in one process.
Priorities, resets and windows are exactly what a host with heavy streams needs, and a wrapper would repeat them one by
one. iroh promises a stable API within 1.x, so the price comes rarely.

## Turned down

- A transport trait with iroh as its one adapter: indirection with nothing to swap in.
- Stream types of our own: copies of iroh's that lag behind it.
