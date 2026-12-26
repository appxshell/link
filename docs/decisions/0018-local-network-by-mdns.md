# 0018 A host announces itself by mDNS under a derived name, and phones ask the system

2026-12-26. Accepted.

## Context

A host without a relay that gets a new address is lost to its devices until they pair again, even in the same room. The
plan was mDNS. iOS lets an app send multicast only with an entitlement that Apple grants app by app, which every
embedding app would have to request; Android drops multicast answers unless the app holds a lock.

## Decision

A host is an ordinary DNS-SD service, `_xshell-link._udp`, whose name is derived from its identity by a one-way
function. Clients on Windows and Linux ask for the service themselves. On iOS, Android and macOS the client resolves
`<name>.local` through the system's own resolver, and takes the port that a host picks by its identity.

An embedding program says for each host whether it is announced.

## Why

- Resolving a `.local` name needs no multicast entitlement on iOS, only the local network permission that a direct
  connection needs anyway ([TN3179](https://developer.apple.com/documentation/technotes/tn3179-understanding-local-network-privacy)),
  and no lock on Android, whose resolver sends the question
  ([DNS Resolver](https://source.android.com/docs/core/ota/modular-system/dns-resolver)).
- The identity never goes out in the open. To a stranger the name is only a name.
- macOS does as iOS does, so that the way iPhones take is tested on every pull request.

The price: a name that stays the same can be followed from network to network. For a computer that travels, the embedding
program can leave the announcement off. And a host that had to take another port isn't found by phones.

The crate is [mdns-sd](https://crates.io/crates/mdns-sd), which answers as the standards say. That is what lets the
system's resolvers find a host.

## Turned down

- `iroh-mdns-address-lookup`: iroh's own, but it announces the identity itself, answers only its own kind of question
  and not the systems' resolvers, sends on one interface only (which may be a VPN's), and on iOS needs the entitlement.
- Browsing through Bonjour's and Android's own interfaces: finds the port too, for native code of ours on both and an
  `NSBonjourServices` entry in every embedding app.
- A name that changes with the day: can't be followed, but needs clocks that agree. It can still come, as a second name.

## Not tried yet

iOS and Android themselves. That their resolvers get an answer rests on their documentation and on a test that asks as
Android does ([Evidence](../design/evidence.md#to-measure-in-m0a)).
