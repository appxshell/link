# The sample client

English | [简体中文](README.zh.md)

The smallest NSH app on `xshell-link`: it joins computers with a pairing link or a short code, remembers them, shows
which are online and by which path, sends them messages and
lets them count in an answer that goes on. It lists the devices of a computer, and invites and removes them. On a computer it can be a host itself.
Use it with the [sample host](../host/README.md) to try link, and as a start for an app of your own. link brings no
screens, so those for joining and for the joined computers are here to copy from.

## Run it

You need [NSH](https://nsh.dev) 0.12 and Rust. From the root of the repository:

```sh
nsh run examples/client
```

Start the sample host on the same computer or another one, paste the link it shows, press **Join** and agree. Then send
a message: the answer is the message with the host's name after it. Press **Count**, and the host sends a number a
second until you stop it; messages are still answered at once.

## Two computers with this app alone

On one, turn on **Let devices join this computer**, press **Invite a device** and copy the link. On the other, paste it
and press **Join**. Each then shows the other online, and the first answers messages and counts, as the sample host does.
It is a host only while the switch is on and the app is open. Without a relay both have to be on the same network. To
reach it from elsewhere, enter a relay's address under the switch before turning it on:
[one of your own](../../deploy/README.md), for example. The app keeps it for the next time. After a change, devices
elsewhere have to connect once on the same network; an app that spares them that passes
[`nextRelays`](../../docs/reference/link-host.md#hostoptions) first.

## On a phone

`nsh run examples/client --target ios` or `--target android`. To reach a host from elsewhere, give the
_host_ a relay; the app takes it from the link.

## Join with a short code

The field takes the twelve digits of a [short code](../../docs/design/short-code.md) as well. The app looks for the
computer in the discovery service that `DISCOVERY` in `src/connection.ts` names, `https://dns.link.xshell.app`, which
**isn't up yet**: until it is, a code can't be looked up, and links work. To try codes, run a discovery service of your
own, put its address there, and start the sample host with `--code`, `--relay` and the same `--discovery`.

## Links that open the app

`nsh.json` claims `https://link.xshell.app/pair`, the page the sample host's links lead to. Phones open the app for such
a link, once scanned or pressed, only when the site says that the app is its own. An app of yours claims a page on your
own site instead:

- `"links"` in its `nsh.json`, and that page as the host's `pairing_page`.
- The page itself, for a phone where the link doesn't open the app. [The sample's](pairing-page/index.html) shows how to
  copy the link into the app. The page can read the ticket, so it has nothing on it from another site.
- `/.well-known/apple-app-site-association` for iOS, with the Apple team in front of the app's `id`:

  ```json
  {
    "applinks": {
      "details": [{ "appIDs": ["<team>.app.xshell.link-sample"], "components": [{ "/": "/pair" }] }]
    }
  }
  ```

- `/.well-known/assetlinks.json` for Android, with the package name and the SHA-256 fingerprint of the certificate the
  app is signed with. NSH writes a `-` in the `id` as `_`:

  ```json
  [
    {
      "relation": ["delegate_permission/common.handle_all_urls"],
      "target": {
        "namespace": "android_app",
        "package_name": "app.xshell.link_sample",
        "sha256_cert_fingerprints": ["<fingerprint>"]
      }
    }
  ]
  ```

The page and these two files aren't at link.xshell.app yet. Until they are, paste the link.

## How it is made

- `App.tsx`: the entry
- `theme.json`: ui.xshell's theme for apps, unchanged. Yours has your colors in it
- `src/Home.tsx`: the screen
- `src/PairDevice.tsx`, `src/PairingLinks.tsx`: joining with what the person enters, and with a link that opened the app
- `src/JoinQuestion.tsx`: the question before joining, which both ask. [Your app has to ask it
  too](../../docs/reference/link.md#what-the-app-has-to-do)
- `src/HostList.tsx`, `src/LinkStatus.tsx`: the joined computers, and whether one can be reached
- `src/Messages.tsx`: what the sample does with a host: messages and the count
- `src/ThisComputer.tsx`, `src/DeviceList.tsx`: this computer as a host, the invitation, and the devices that have joined
- `src/HostDevices.tsx`: the devices of a joined computer, managed from here
- `src/Invitation.tsx`: a link for one more device, for both
- `src/hosting.ts`: starting as a host, and what it answers
- `src/connection.ts`: starting, and the sample host's protocol
- `src/failures.ts`: what a person reads when something fails
- `locales/app.yml`: its words in three languages
- `App.test.tsx`: the screen alone, with `nsh test`. `tests/sample_client.rs` at the repository's root runs the app
  against a real host

It uses only what `xshell-link` offers any app: [`Link`](../../docs/reference/link.md) and
[`LinkHost`](../../docs/reference/link-host.md).
