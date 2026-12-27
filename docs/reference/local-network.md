# Local network announcement

How a paired device finds its host on the same network, with no relay and no address that still holds. An embedding app
needs none of this: a host announces itself when [`HostConfig::announce_locally`](host.md#hostconfig) says so, and every
[client](client.md) looks by itself. It is for whoever works on link itself, or wonders what link says on a network. The
reasons are in [Connections](../design/connections.md#finding-a-host-again).

## What a host says

An ordinary DNS-SD service by multicast DNS (RFC 6763 and 6762), on every network the computer is on: when the host
starts, when a device asks, and when the computer's addresses change. When it stops, it takes it back.

| Record     | Name                              | Value                                                |
| ---------- | --------------------------------- | ---------------------------------------------------- |
| PTR        | `_xshell-link._udp.local.`        | `<name>._xshell-link._udp.local.`                    |
| SRV        | `<name>._xshell-link._udp.local.` | The UDP port the host listens on, at `<name>.local.` |
| TXT        | `<name>._xshell-link._udp.local.` | Empty                                                |
| A and AAAA | `<name>.local.`                   | The computer's addresses on that network             |

`<name>` is made from the host's identity: BLAKE3 in its key derivation mode, with the context
`link.xshell 2026-12-26 local network name` and the 32 bytes of the identity as key material; the first 16 bytes of the
result, in base32 (RFC 4648, no padding, lower case). So 26 characters, such as `4zq3m5…`.

- **It isn't the identity.** Whoever only listens can't begin a connection to the host, and learns neither its name, nor
  what app it is, nor which devices are its own.
- **It stays the same**, so somebody who listens on two networks can tell that the same host was on both.

## How a device looks

Each time a client begins to connect to a host, beside trying the addresses it knows, for 10 seconds at most. A client
that is connected to all its hosts asks nothing. What it finds is one more address to try: who answers there still has to
prove the host's identity, so a false answer gains nothing. Once connected, [the host says](control.md) where it is, and
the device remembers that.

| System              | How                                                                                    | What passes on the network      |
| ------------------- | -------------------------------------------------------------------------------------- | ------------------------------- |
| Windows, Linux      | link asks for `_xshell-link._udp.local.` and picks its host from the answers           | That some app looks for a host  |
| macOS, iOS, Android | The system resolves `<name>.local`. The port is the one the host takes by its identity | The name of the host looked for |

A phone can't tell the port that a host had to take when [its own was in use](host.md#where-devices-find-it), and
doesn't find it this way until it has its own again.

## Limits

- It ends at the router: another subnet, most guest networks and some office networks don't pass multicast on.
- A container on Docker's own network is on a network of its own. With `--network host`, on Linux, it is announced.
- Android resolves `.local` names on devices updated since November 2021, and not over a VPN.
- iOS and macOS ask the person whether the app may find devices on the local network. After a no, nothing is found.
