# The sample client

English | [简体中文](README.zh.md)

The smallest NSH app on `xshell-link-nsh`: it pairs with computers by scanning or pasting their pairing code, remembers them,
shows which are online and by which path, sends them messages and lets them count in an answer that goes on. It lists the
devices of a computer, renames and removes them. On a computer it can be a host itself.
Use it with the [sample host](../host/README.md) to try link, and as a start for an app of your own. link brings no
screens and no camera, so the screens for pairing and for the paired computers are here to copy from.

## Run it

You need [NSH](https://nsh.dev) 0.12 and Rust. From the root of the repository:

```sh
nsh run examples/client
```

Start the sample host on the same computer or another one, and scan the QR code it shows, or paste the text below it.
That pairs the two at once, and the page of the computer opens. Send a message there: the answer is the message with the
host's name after it. Press **Count**, and the host sends a number a
second until you stop it; messages are still answered at once.

## Two computers with this app alone

On one, turn on the switch that lets devices pair with this computer, and show a pairing code. On the other, scan it, or
copy the text and paste it. Each then shows the other online, and the first answers messages and counts, as the sample
host does. It is a host only while the switch is on and the app is open. Without a relay both have to be on the same network. To
reach it from elsewhere, enter a relay's address under **Relay** before turning the switch on:
[one of your own](../../deploy/README.md), for example. The app keeps it for the next time. After a change, devices
elsewhere have to connect once on the same network; an app that spares them that passes
[`nextRelays`](../../docs/reference/link-host.md#hostoptions) first.

## On a phone

`nsh run examples/client --target ios` or `--target android`. To reach a host from elsewhere, give the
_host_ a relay; the app takes it from the pairing code.

## Scanning

link takes a pairing code as text and leaves the camera to the app. This one uses two packages of others:
[`nsh-camera`](https://crates.io/crates/nsh-camera) for the pictures and
[`nsh-qr-code`](https://crates.io/crates/nsh-qr-code) to read them and to make the codes it shows.

- Both are young, and scanning **hasn't been tried on a phone or with a real camera yet**. Pasting works without them.
- `nsh.json` says why the app wants the camera, which the system shows when it asks. `nsh-camera` also declares the
  microphone, which `nsh.json` has no way to leave out; the app never uses it.
- On Linux, building needs GStreamer: `libgstreamer1.0-dev` and `libgstreamer-plugins-base1.0-dev` on Debian and Ubuntu.

## How it is made

- `App.tsx`: the entry
- `theme.json`: ui.xshell's theme for apps, unchanged. Yours has your colors in it
- `src/Home.tsx`, `src/HostPage.tsx`, `src/navigation.ts`: the first screen, the page of one computer, and the way
  between them. On a phone the system draws the header and the way back
- `src/MyComputers.tsx`: how to pair with the first computer, and then the list, with another behind a button
- `src/PairDevice.tsx`: pairing with a scanned or pasted code
- `src/CodeScanner.tsx`, `src/scanning.ts`: the camera picture, and looking for a code in it
- `src/PairingCode.tsx`, `src/QrCode.tsx`: a pairing code to show, as a QR code and as text
- `src/HostList.tsx`, `src/LinkStatus.tsx`: the paired computers, and whether one can be reached
- `src/device.ts`: what this device is, and what others show it as
- `src/Messages.tsx`: what the sample does with a host: messages and the count
- `src/ThisComputer.tsx`, `src/DeviceList.tsx`: this computer as a host, and the devices paired with it
- `src/HostDevices.tsx`: the devices of a paired computer, managed from here
- `src/hosting.ts`: starting as a host, and what it answers
- `src/connection.ts`: starting, and the sample host's protocol
- `src/failures.ts`: what a person reads when something fails
- `locales/app.yml`: its words in three languages
- `App.test.tsx`: the screen alone, with `nsh test`. `tests/sample_client.rs` at the repository's root runs the app
  against a real host

It uses only what `xshell-link-nsh` offers any app: [`Link`](../../docs/reference/link.md) and
[`LinkHost`](../../docs/reference/link-host.md).
