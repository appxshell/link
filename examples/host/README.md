# The sample host

English | [简体中文](README.zh.md)

The smallest program that plays host on `xshell-link-rust`: no screen, no NSH. It shows a pairing code as a QR code in the
terminal, remembers the devices that pair, and answers what they send. Use it to try link, and as a start for a host of
your own.

The [sample client](../client/README.md) is the app for the other device. Scan the code
there, or paste the text below it.

## Run it

You need Rust. From the root of the repository:

```sh
cargo run -p sample-host -- --state-folder ~/.local/state/sample-host --name "Home computer"
```

```
Home computer is running. Press Ctrl-C to stop it.

To pair a device, scan this in the app on it, or paste the text below there.
It lets one device in, within 5 minutes.

(the QR code)

link1…

Aning's phone has paired
Aning's phone is connected
Aning's phone: "hello"
```

It answers `hello, from Home computer`. To a request for `/count` it sends a number a second, until
the device wants no more.

The first code comes by itself. For another device, press Enter, or start it with `--pair`. Whoever sees a code first
can use it, so share the terminal's output only once the code is used or has expired.

| Option               | What it is                                                                                                                                               |
| -------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `--state-folder`     | Where it keeps its key and its paired devices. Required. Losing the folder is losing every pairing                                                       |
| `--name`             | What devices show it as. "Sample host" if not given                                                                                                      |
| `--relay <URL>`      | A relay that devices elsewhere reach it through; can be given more than once. Without one, only devices that can reach the computer directly get through |
| `--next-relay <URL>` | A relay it will move to. Devices that connect meanwhile remember it, so that nobody pairs again: once all have, start it with that relay as `--relay`    |
| `--unannounced`      | Don't say on the local network where it is. Otherwise it does, and a paired device on the same network finds it at a new address and with no relay       |
| `--pair`             | Show a pairing code at start even if a device has already paired                                                                                         |

Until Link Relay runs, iroh's public relays do for development. The one in Asia is
`--relay https://aps1-1.relay.n0.iroh.link`. A relay sees which devices connect and when, never what they say.

## In Docker

```sh
docker build -f examples/host/Dockerfile -t sample-host .
docker run -d --name sample-host --restart unless-stopped -v sample-host:/var/lib/sample-host \
  sample-host --name "Home server" --relay https://aps1-1.relay.n0.iroh.link
docker logs sample-host
```

The log shows the pairing code. The named volume holds the key and the paired devices, so the container can be
removed and made again, from a newer image too, and nobody has to pair again. Give it a relay: from inside Docker's own
network, others can seldom reach the container directly. On Linux, `--network host` also lets them, and
lets devices on the same network find it.

For one more device, stop the container and run it once with `--pair`, or run it with `-it` and press Enter.

## How it is made

- `src/main.rs`: the options, the answers to requests, and stopping
- `src/pairing_code.rs`: the pairing code, and what becomes of it

It uses only what [`xshell-link-rust` offers any program](../../docs/reference/README.md). It answers HTTP with axum:
`POST /messages` with the text followed by `, from` and the host's name, and `GET /count` with a line each second.
