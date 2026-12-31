# The sample host

English | [简体中文](README.zh.md)

The smallest program that plays host on `xshell-link-sdk`: no screen, no NSH. It shows a pairing link as a QR code in the
terminal, remembers the devices that pair, and answers what they send. Use it to try link, and as a start for a host of
your own.

The [sample client](../client/README.md) is the app for the other device. The page the links lead to isn't up yet, so
paste the link in the app instead of scanning the code.

## Run it

You need Rust. From the root of the repository:

```sh
cargo run -p sample-host -- --state-folder ~/.local/state/sample-host --name "Home computer"
```

```
Home computer is running. Press Ctrl-C to stop it.

To pair a device, scan this with its camera or paste the link in the app.
It lets one device in, within 5 minutes.

(the QR code)

https://link.xshell.app/pair#link1…

Aning's phone has paired
Aning's phone is connected
Aning's phone: "hello"
```

It answers `hello, from Home computer`. To a stream that starts with the line `count` it sends a number a second, until
the device ends its side.

The first link comes by itself. For another device, press Enter, or start it with `--invite`. Whoever sees a link first
can use it, so share the terminal's output only once the link is used or has expired.

| Option                 | What it is                                                                                                                                               |
| ---------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `--state-folder`       | Where it keeps its key and its paired devices. Required. Losing the folder is losing every pairing                                                       |
| `--name`               | What devices show it as. "Sample host" if not given                                                                                                      |
| `--relay <URL>`        | A relay that devices elsewhere reach it through; can be given more than once. Without one, only devices that can reach the computer directly get through |
| `--next-relay <URL>`   | A relay it will move to. Devices that connect meanwhile remember it, so that nobody pairs again: once all have, start it with that relay as `--relay`    |
| `--unannounced`        | Don't say on the local network where it is. Otherwise it does, and a paired device on the same network finds it at a new address and with no relay       |
| `--pairing-page <URL>` | The page its links lead to, which an app has to claim. `https://link.xshell.app/pair` if not given                                                       |
| `--discovery <URL>`    | The web address of a discovery service, by which a device finds it with a short code. The device needs the same one                                      |
| `--code`               | Like `--invite`, and show a short code with each link, for a device where the link can be neither scanned nor pasted. Needs `--discovery` and `--relay`  |
| `--invite`             | Show a link at start even if a device has already paired                                                                                                 |

With `--code` it also shows `Or type this code in the app: 4821 5932 0718`. After three wrong codes it says so, and only
the link still works. The [sample client](../client/README.md#join-with-a-short-code) takes it, on
the same discovery service.

Until Link Relay runs, iroh's public relays do for development. The one in Asia is
`--relay https://aps1-1.relay.n0.iroh.link`. A relay sees which devices connect and when, never what they say.

## In Docker

```sh
docker build -f examples/host/Dockerfile -t sample-host .
docker run -d --name sample-host --restart unless-stopped -v sample-host:/var/lib/sample-host \
  sample-host --name "Home server" --relay https://aps1-1.relay.n0.iroh.link
docker logs sample-host
```

The log shows the QR code and the link. The named volume holds the key and the paired devices, so the container can be
removed and made again, from a newer image too, and nobody has to pair again. Give it a relay: from inside Docker's own
network, others can seldom reach the container directly. On Linux, `--network host` also lets them, and
lets devices on the same network find it.

For one more device, stop the container and run it once with `--invite`, or run it with `-it` and press Enter.

## How it is made

- `src/main.rs`: the options, and the loop that accepts connections, answers them and stops
- `src/invitation.rs`: the QR code, the short code and what becomes of an invitation

It uses only what [`xshell-link-sdk` offers any program](../../docs/reference/README.md). Its protocol, `xshell/sample/1`, is
one two-way stream for each message: the text there, and the text back followed by `, from` and the host's name.
