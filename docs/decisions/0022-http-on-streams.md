# 0022 Apps exchange data by HTTP on link's streams

2026-12-31. Accepted. Changes [0005](0005-app-protocols-on-streams.md), which had every app bring a message format.

## Context

A request was bytes there and bytes back. The first app then made a method name, a result, named errors and a stream of
lines on top of it, which is a small HTTP of its own, and every app would.

## Decision

- link carries HTTP/1.1, one request on each stream, over `xshell/link/http/1`. Apps see `fetch` on the client and `serve`
  on the host, with their platform's own types: `Request` and `Response` in TSX, the `http` crate's and `tower`'s in Rust.
- The bare request goes. Streams for protocols of an app's own stay.
- link still proxies nothing: the app answers in its own process, and is told which device asks.

## Why

Developers know it, a Rust host uses axum as it is, and statuses, headers and streaming bodies need no design. HTTP/1.1 on
a stream of its own has none of its old troubles: QUIC runs the requests side by side. hyper is in link's dependencies
already, through iroh.

The price: some hundred bytes of head for each request, and one more protocol that link promises to keep.

## Turned down

- HTTP's names without its meaning: a `fetch` with no path or status would mislead.
- HTTP/3 through `iroh-h3`: it stands on `h3` 0.0.x and wants a connection to itself, for what a stream each gives already.
- `iroh-http-core`, which does the same as this: it makes the endpoint itself, where the roster check has no place, and is
  tied to exactly iroh 1.5.0.
