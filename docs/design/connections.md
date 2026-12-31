# Connections

What runs between a host and its devices once they know each other.

## Protocols

Each embedding app has one iroh endpoint for the role it plays. An app that plays both has two, and is two devices.
Connections are sorted by ALPN:

| ALPN                   | For                                                         | Who listens                 |
| ---------------------- | ----------------------------------------------------------- | --------------------------- |
| `xshell/link/pair/1`   | Pairing                                                     | link, as host               |
| `xshell/link/ctl/1`    | Control protocol: presence, goodbyes, addresses             | link, as host               |
| `xshell/link/http/1`   | The app's requests, as HTTP                                 | link, for the app's handler |
| `xshell/link/manage/1` | A paired device manages the host's devices                  | link, as host               |
| `xshell/<app>/<n>`     | The app's own protocol, version `n`, such as `xshell/dsh/1` | The app, as host            |

`xshell/link/` is link's; a host can't register an ALPN under it. Apps' prefixes keep them apart.

A connection from an identity that isn't on the roster is closed before anything else happens, except on the pairing
ALPN. A connection that passes hands the app the device's identity and roster name with every stream. Host and app are
one process, so no other program on the computer can pretend to be a device.

## What iroh brings

link writes nothing for what iroh does, and looks there first:

| From iroh                                                                                             | link adds                                       |
| ----------------------------------------------------------------------------------------------------- | ----------------------------------------------- |
| Identity by key, encryption, direct paths through NATs, relays as a fallback, moving between networks | Nothing                                         |
| Many streams on a connection, priorities, flow control                                                | HTTP on them                                    |
| Noticing that the other side is gone, for each connection as long as it says                          | How long, and showing it                        |
| The path in use, its round trip, whether the relay is connected                                       | Showing it                                      |
| `iroh-relay`, `iroh-dns-server`                                                                       | Their configuration                             |
| Tickets                                                                                               | The one-time secret in them                     |
| Publishing where a host is, and looking it up (`PkarrPublisher`, `DnsAddressLookup`)                  | The service's address, once ours runs           |
| `network_change()`, for systems that don't tell native code                                           | Calling it when a phone's app returns (planned) |
| `iroh-blobs`: files that resume and are checked                                                       | Nothing yet: M2                                 |

iroh knows no pairing, no list of trusted devices and no names for them: that is link. Its mDNS lookup announces the
identity and needs an entitlement on iOS, so link has [its own](../decisions/0018-local-network-by-mdns.md).

## Streams

An app has two ways to talk:

- **Request**: HTTP/1.1, one request and its answer on a stream of link's own ALPN
  ([0022](../decisions/0022-http-on-streams.md)). Either body can go on for as long as it likes.
- **Two-way stream** on a protocol of the app's own, to which link adds nothing: open as long as both want it. One-way
  streams exist too, on the Rust side.

A device's requests to one host share one connection, and so do its streams on one protocol, which the client makes for the first
and keeps. Making one takes several round trips, and through a relay each is long. The connection isn't used for new
ones after the host was offline in between: it may be dead without knowing.

A host can also open streams to a connected device. link proxies nothing: the app itself answers, in
its own process ([0005](../decisions/0005-app-protocols-on-streams.md)). And lending a host's local port to a device is not in the first
version.

How streams share a connection. The numbers are defaults read in the source of iroh 1.7 and noq 1.7, not measurements:

| Topic        | Behaviour                                                                                                                                                          | What to do                                                                                            |
| ------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ----------------------------------------------------------------------------------------------------- |
| Number       | Each side may have 100 two-way and 100 one-way streams open towards the other; opening more waits, and isn't an error. Up to 2^62 over a connection's life         | A host with many devices can lower it: worst-case memory is about open streams × each stream's window |
| Slow readers | Each stream has its own receive window, 1.25 MB, so a slow reader holds up only its stream. The connection's receive window has no limit; its send window is 10 MB | Nothing                                                                                               |
| Priority     | The sender gives a stream a priority; higher always goes first, equals take turns. It orders only what that side sends                                             | Both roles expose it. Long-lived sync streams high, file streams low                                  |
| On a relay   | All streams share one TCP connection to the relay: a lost packet holds up all of them, whatever their priority, and so does the relay's rate limit                 | At most one or two heavy streams per device at a time                                                 |
| Chunks       | A stream is a flow of bytes; an app's chunk size matters only for resuming                                                                                         | Choose it for resuming                                                                                |
| Which path   | A connection lists its paths, each with whether it is relayed, whether it is in use and its round-trip time, and reports changes                                   | Show it to people                                                                                     |

## Presence

- A connection counts as online by any path it has. iroh selects one path for all connections with a device, and while a
  dead one from before is left, that can be a path a new connection doesn't have.
- From its start to its end a client keeps a connection to each joined host for this alone, beside the app's own. The
  app always knows, and it costs a few small packets every few seconds.
- A host says goodbye to connected devices before it stops, so they see it offline at once. Closing the connection is
  the goodbye. Before the computer sleeps it should do the same; that isn't built.
- When a host vanishes without a goodbye, devices notice by silence. The target is within 15 seconds.
- iroh's defaults alone don't reach that on a relayed path: it sends a keep-alive every 5 seconds and gives up on a
  direct path after 15, but on a relayed path only after 30, to survive the relay reconnecting. So the connection for
  presence is made with a shorter patience of its own, which QUIC keeps at both sides; losing it costs nothing, since the
  device makes another. M0a settles [its timing](../reference/control.md#timing). One thing to look at: on a relay a large
  answer to the same device shares one TCP connection with it, and could hold it up.
- Presence decides nothing: a device may try a host that shows offline, and an app's connection isn't closed when
  the one for presence is lost.
- "Offline" means only that the host can't be reached. link can't tell a computer that is off from a program that isn't
  running.

## Finding a host again

link uses no discovery service yet. The pairing link's ticket carries the host's relay URL. From then on the
host tells each device that connects where it is found, over the control protocol, and the device keeps it in its joined
hosts:

- **All the relays it may be at**, not only the one it is at. iroh picks the nearest of a host's relays, and may pick
  another after the next start.
- **The relays it will move to.** A device that is away while the host changes relay would look for it at the old one.
  So the person names the new relay first, and changes over once the devices have connected
  ([how](../reference/host.md#moving-to-another-relay)).
- **Its own addresses.** They help only as long as a device can tell the port, so a host listens on one of two ports
  picked by its identity, and a device tries both. A host on a home network is then found after a restart with no relay
  at all. Two, because Windows keeps some ports back for itself, and was seen to do so only among those that the first is
  picked from ([measured](evidence.md#verified)).

On the same network a device finds its host with none of these: the host says by mDNS where it is, and a device that
begins to connect looks for it there ([what exactly](../reference/local-network.md)).

- **It says a name, not its identity.** Only who has the identity can work the name out, so the network learns neither
  whom to connect to nor what app runs. The name doesn't change, so it can be followed from one network to the next: the
  embedding program decides whether its host is announced.
- **Phones leave the asking to the system.** An app of its own can't send or hear multicast on iOS without an
  entitlement from Apple, nor surely on Android ([0018](../decisions/0018-local-network-by-mdns.md)).
- **It asks only while it looks.** A device that is connected sends nothing, to spare the network and the battery.

This misses one case: a device elsewhere that hasn't connected since before the host moved. Until M1 it pairs again. M1
closes it with our own `iroh-dns-server` (at `dns.link.xshell.app`), which a self-hoster can also run. See
[Relay](relay.md#discovery). The same service lets a device [find a host by short
code](identity-and-pairing.md#pairing).

The relay list ships with ours and can be replaced. iroh measures the relays and settles on the nearest, so adding a
region needs no change in link's code, only in the list.

## Platforms

| Platform               | How link runs                                                                  | Limits                                                                                                                                                      |
| ---------------------- | ------------------------------------------------------------------------------ | ----------------------------------------------------------------------------------------------------------------------------------------------------------- |
| macOS, Windows, Linux  | `xshell-link` linked into the app; `xshell-link-sdk` linked into its server    | A host is offline while its program isn't running                                                                                                           |
| Headless Linux, Docker | `xshell-link-sdk` alone, without NSH, kept running by systemd or the container | Paired and managed from other devices                                                                                                                       |
| iOS                    | `xshell-link` linked into the app                                              | The system suspends the network soon after the app leaves the screen, so it connects in the foreground only. It is not a VPN and needs no Network Extension |
| Android                | `xshell-link` linked into the app                                              | Foreground only at first; staying connected in the background needs a foreground service and its notification                                               |
| Browser                | Not before M2, as best effort                                                  | Relayed paths only. Whether iroh's wasm build runs inside NSH's single-threaded web runtime is unknown                                                      |

On phones, `xshell-link` follows the app's lifecycle: it lets go when the app leaves the screen and reconnects when it
returns.

Two things about NSH matter here:

- **NSH's network permissions don't cover link.** `capabilities.network` checks `fetch`, WebSocket and `net.connect`;
  iroh opens its own UDP sockets. So `xshell-link` checks for itself which app, or which signed package, may use which
  ALPN.
- **A signed package can only call what its host app already links.** An app that will be delivered as a signed package
  needs `xshell-link` in the host app in advance.
