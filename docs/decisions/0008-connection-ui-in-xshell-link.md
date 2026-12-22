# 0008 The connection UI lives in xshell-link

2026-12-18. Accepted.

## Context

Every app needs the same screens: pair a device, list hosts, show the connection. They could live in ui.xshell, in
link, or in each app.

## Decision

`xshell-link` exports them, built from ui.xshell's components. link depends on ui.xshell, never the other way. DSH Shell
embeds them and writes no pairing of its own.

## Why

These screens change with the connection logic, so they are released with it. ui.xshell stays free of anything about
connections.

## Turned down

- In ui.xshell: it would have to depend on link.
- In each app: the same screens written many times, with pairing done slightly differently in each.
