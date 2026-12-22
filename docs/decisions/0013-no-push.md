# 0013 link doesn't do push

2026-12-21. Accepted.

## Context

A device whose app isn't running can't be reached through link. Apps want to notify it anyway, which goes through
Apple's and Google's services with credentials that belong to one app.

## Decision

Push is each app's own. link has no push code, and neither does Link Relay. An app's push relay may run on the same
server as Link Relay and share its monitoring, as separate code, deployed separately. The documentation says that
hosting your own Link Relay doesn't affect an app's own push notifications, and names no app.

## Why

Push credentials are tied to an app's identity in the stores, so a shared service would have to hold every app's.
Keeping it apart means self-hosters get a plain relay, and sharing a server saves running a second one.

## Turned down

- Push in Link Relay: it would stop being independent of apps, and self-hosted relays couldn't provide it.
