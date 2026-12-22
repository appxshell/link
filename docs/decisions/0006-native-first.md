# 0006 Phones and computers first, the browser later

2026-12-18. Accepted.

## Context

iroh runs in a browser through WebAssembly, but only over a relay. NSH's web runtime is WebAssembly too, and nobody has
tried the two together.

## Decision

iOS, Android, macOS, Windows and Linux are supported. The browser is best effort from M2, if iroh's wasm build proves
to run inside NSH's web runtime. DSH's web version waits for it.

## Why

People mostly use phones and computers. A host has no address a browser could open, so a web app can reach it only
through link.

## Turned down

- A gateway server that speaks to browsers for us: it would decrypt what passes, ending encryption between the devices.
- Supporting the browser from the start: it would hold up every other platform for the one without direct paths.
