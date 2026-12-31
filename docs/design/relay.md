# Relay

A relay introduces two devices and forwards their encrypted data when no direct path opens. **Link Relay** is the public
one we run: upstream [`iroh-relay`](https://github.com/n0-computer/iroh/tree/main/iroh-relay) with the configuration in
`deploy/`. There is no relay code of ours, and it knows nothing about any app.

## Ways to run

| Way           | What it takes                                                                     | For                                                                          |
| ------------- | --------------------------------------------------------------------------------- | ---------------------------------------------------------------------------- |
| Default       | Nothing: the app starts link with our relay's address. link itself has no default | Most people                                                                  |
| Host your own | The Docker Compose file in `deploy/`. Then change the app's relay setting         | People with a server, teams, anyone who wants to keep metadata to themselves |

A host that changes relay tells its devices beforehand, so that nobody pairs again
([how](../reference/host.md#moving-to-another-relay)).

There is no relay built into a host: link has no program of its own to carry one
([0001](../decisions/0001-package-not-program.md)).

link doesn't send push notifications. Hosting your own Link Relay changes only the relay used for connections, and
doesn't affect an app's own push notifications. The [self-hosting guide](../../deploy/README.md) says this in both
languages.

## Our relay

- **Today**: one small server in the US, at `relay.link.xshell.app`, set up by the guide in `deploy/`. It serves our own
  development and isn't announced: far from most users, and nobody is told when it fails.
- **Where**: Singapore, one server, because most users are in Singapore and Southeast Asia. A second region is decided
  by where users turn out to be; Tokyo and Jakarta are the candidates.
- **Open to everyone, with a rate limit on each connection and a limit on connections from one address.** Without accounts there is no reliable way to tell clients
  apart, and what passes is encrypted; the risk is wasted traffic. The limit starts low and is adjusted from
  monitoring.
- **n0's public relays** are listed as a fallback during development only. n0 says they are for development and hobby
  use. A released link lists only ours, and people can add others
  ([0007](../decisions/0007-one-open-relay.md)).
- **An app's own push relay may share the server** and its monitoring. It is that app's code, deployed separately; Link
  Relay stays free of it, so self-hosters get a plain relay ([0013](../decisions/0013-no-push.md)).

## Running it

| Topic       | Setting                                                                                                                                                                                                                                                                                                                                                                             |
| ----------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Program     | The Docker image `n0computer/iroh-relay` or a release binary, at the same iroh 1.x minor version as link. Version 1.6 brought relay protocol v3, so both sides move together                                                                                                                                                                                                        |
| Ports       | TCP 443 (HTTPS and relaying over WebSocket, and certificate requests), UDP 7842 (telling a device its public address, which opening a direct path relies on; off upstream), TCP 80 (only the check for a network that wants a sign-in first). Metrics on 9090, which upstream opens to everyone and we to the server alone                                                          |
| Certificate | `cert_mode = "LetsEncrypt"` requests it through port 443 and renews it; it needs the domain pointed at the server and a contact address. With another port, a certificate renewed by something else, read again once a day (`cert_mode = "Reloading"`). link accepts public authorities only                                                                                        |
| Health      | `https://<relay domain>/healthz`                                                                                                                                                                                                                                                                                                                                                    |
| Rate limit  | `[limits.client.rx]` `bytes_per_second`; upstream has none by default, and ours is 256 KiB a second, enough for text and commands; large files over a relay are slow                                                                                                                                                                                                                |
| Connections | From one address, 64 at a time and 60 new ones a minute, dropped beyond that by the server's firewall (`deploy/firewall.nft`): the limit that upstream's configuration names isn't built there yet. Not stricter, because many phones share an address on a mobile network. The addresses are only in memory. The relay may use 256 MB, so that a flood stops it and not the server |
| Container   | On the host's network, because the relay reports the address a device comes from. Read-only, with no privilege but opening ports below 1024. Stopped with SIGINT, the only signal it hears                                                                                                                                                                                          |
| Access      | Everyone, on ours. Your own can list identities (`access.allowlist`), once an app shows people theirs. A shared token (`access.shared_token`) shuts devices out: a device takes the host's relay from the pairing code, which has no place for its token                                                                                                                            |
| Monitoring  | The relay's Prometheus metrics: at least connections and bytes forwarded. These are the server's own numbers, not telemetry from apps                                                                                                                                                                                                                                               |
| Log         | Errors only, connections that fail among them, with the time and the reason. No device's address or identity is written anywhere: `RUST_LOG` in `compose.yaml` holds the level there, since any more would name them                                                                                                                                                                |

## What it needs

For M0, all of it outside this repository, and the server is the only part that costs money:

- A server in Singapore with a public IPv4 address, preferably IPv6 too, that allows UDP and opens the ports above. A
  relay is light and keeps no state; 2 cores and 2 to 4 GB is enough to start.
- Names under `link.xshell.app`: `relay.link.xshell.app`, which the development relay has, and
  `relay-sg.link.xshell.app` for the one in Singapore, and `link.xshell.app` for the website.
- A shared contact address for certificates.

Later: a crates.io account to publish the crates (M1), and an image of our own on GitHub's container
registry, only if the upstream image with mounted configuration stops being enough.

## Cost

An estimate; no provider's price has been checked. The server is small, and bandwidth decides the bill: Singapore's
costs more than in the US or Europe, so compare included traffic and the price beyond it. Only relayed traffic counts.
n0 says about 95% of data goes direct. Browsers, once supported, will always be relayed. Text conversations are light;
file transfer needs a new estimate.

For comparison, n0 hosts relays at 199 USD per region a month with 250 GB included and 0.09 USD per GB after that (read
2026-12-18), which bounds what running our own is worth.
