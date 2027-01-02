# link.xshell design overview

link.xshell has one aim: an app on your phone reaches the same app on your computer, wherever both are, with nothing
to sign up for and nobody in between able to read what they say. This overview sets the goals, the principles and the
shape of the whole; each part has its own page.

## Goals

In priority order; an earlier goal wins over a later one.

| Goal             | What it looks like                                                                                                   |
| ---------------- | -------------------------------------------------------------------------------------------------------------------- |
| G1 Private       | Only the two devices can read the data. No account, no telemetry, nothing about people kept on our servers           |
| G2 It connects   | A paired phone on mobile data reaches the computer at home; a direct path is used whenever one opens                 |
| G3 Yours to run  | Changing one setting moves an app to a relay you host. Nothing works only against ours                               |
| G4 One package   | Every app gets pairing, devices and connections from the same code, in Rust or TSX, and writes only its own protocol |
| G5 Honest status | The app can always say whether the host is reachable and whether the path is direct or relayed                       |

## Principles

1. **A package, not a program.** link lives inside the apps that use it. Keeping a computer reachable is the app's job,
   not link's ([0001](../decisions/0001-package-not-program.md)).
2. **The key is the identity.** A device is its public key. Trust is a line in a host's roster
   ([0003](../decisions/0003-no-accounts.md), [0004](../decisions/0004-roster-per-host.md)).
3. **iroh encrypts and connects; link decides who gets in.** Anyone who knows an identity can dial it, so every
   connection is checked against the roster first.
4. **link carries bytes; apps give them meaning.** App protocols run on link's streams unchanged. Permissions, stored
   data and push belong to the app ([0005](../decisions/0005-app-protocols-on-streams.md),
   [0012](../decisions/0012-app-data-stays-with-the-host.md), [0013](../decisions/0013-no-push.md)).
5. **Phones and computers first.** iOS, Android, macOS, Windows and Linux are supported; the browser comes later, as
   best effort ([0006](../decisions/0006-native-first.md)).

## The whole system

There are two kinds of thing: link inside each app, and a relay.

```mermaid
flowchart LR
  subgraph phone [Phone]
    app[App, as client]
  end
  subgraph computer [Computer or server]
    server[App, or its program without a screen, as host]
  end
  app <== "direct path, when one opens" ==> server
  app <-. "relayed path, encrypted end to end" .-> relay[Link Relay, or your own]
  relay <-.-> server
```

The two devices first meet through the relay; iroh then tries to open a direct path, and once it has one the relay
carries nothing more. The host handles streams in its own process and opens no port to the internet.

Which program is the host is the app's choice. It can be the app people see, which is then a host while it runs
([0021](../decisions/0021-hosts-in-apps.md)), or a program without a screen, for a server or a computer that stays
reachable with no app open. How it is kept running (at login, by systemd, in Docker) is the app's choice too.

An interface in the host's own process uses the host directly, without link and without pairing. Where the interface and
the host are two programs on one computer, the interface can be a client, by the same calls a phone uses.

What follows from living inside apps:

- **Each app pairs separately.** With two apps on one computer, a phone pairs with each. Hosts are shown as "App ·
  Computer name", such as "DSH · Home computer", so nobody mixes them up.
- **The host's program not running looks the same as the computer being off.** Devices see "host offline" and can't
  tell which.
- **Each app has its own iroh endpoint** in each role it plays: one UDP port and one connection to the relay each. The
  cost is expected to be small; [M0a measures it](evidence.md#to-measure-in-m0a).
- **The host is Rust or NSH.** Node programs can't embed link.

## Pages

| Page                                            | What it settles                                                                     |
| ----------------------------------------------- | ----------------------------------------------------------------------------------- |
| [Identity and pairing](identity-and-pairing.md) | Keys and where they are kept, the roster, pairing codes, revocation, who may manage |
| [Connections](connections.md)                   | ALPNs, streams, priority and limits, presence, finding a host again, platforms      |
| [Interfaces](interfaces.md)                     | What Rust hosts, clients and TSX apps call, and what an app shows                   |
| [Security](security.md)                         | What link protects against, who handles what, what a relay can see                  |
| [Relay](relay.md)                               | Running Link Relay, hosting your own, cost                                          |
| [Evidence](evidence.md)                         | What is verified, what waits for M0a, what is still open                            |

When a unit gets its first code, its interface moves to `docs/reference/`, which is then its one source, along with the
exact formats these pages leave out. The [host](../reference/host.md), the [client](../reference/client.md), the
[pairing code and protocol](../reference/pairing.md) and the [control protocol](../reference/control.md) are there
already. The page here keeps the reasons and the behaviour.
