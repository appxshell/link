# 0007 One open public relay, in Singapore

2026-12-18. Accepted.

## Context

Devices need a relay to meet and to fall back on. n0's public relays come with no guarantee and are meant for
development. Most users are in Singapore and Southeast Asia.

## Decision

We run one relay in Singapore, open to everyone, with a rate limit on each connection. A second region follows where
users are. n0's relays are a fallback in development; a released link lists only ours, and people can change the list.

## Why

Singapore is Southeast Asia's network hub and needs no filing with mainland China's authorities. Without accounts there
is no reliable way to admit some and refuse others, and since the relay sees only encrypted data, the risk is wasted
traffic, which limits and monitoring contain.

## Turned down

- n0's managed relays: 199 USD per region a month when we looked, against one small server.
- A token built into our apps: anyone could read it out of them, and it would mark our apps apart from others'.
- Several regions from the start: a cost before we know where users are.
