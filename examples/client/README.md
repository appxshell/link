# The sample client

English | [简体中文](README.zh.md)

The smallest NSH app on `xshell-link`: it joins computers with a pairing link, remembers them, shows
which are online and by which path, sends them messages and
lets them count on a stream that stays open.
Use it with the [sample host](../host/README.md) to try link, and as a start for pairing in an app of your own.

## Run it

You need [NSH](https://nsh.dev) 0.11 and Rust. From the root of the repository:

```sh
nsh run examples/client
```

Start the sample host on the same computer or another one, paste the link it shows, press **Join** and agree. Then send
a message: the answer is the message with the host's name after it. Press **Count**, and the host sends a number a
second until you stop it; messages are still answered at once.

On a phone, `nsh run examples/client --target ios` or `--target android`. To reach a host from elsewhere, give the
_host_ a relay; the app takes it from the link.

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
- `src/connection.ts`: the only file that calls `Link`: starting, the question before joining, sending
- `src/failures.ts`: what a person reads for each of link's error codes
- `src/presence.ts`: a host's presence in words
- `src/Home.tsx`, `src/HostCard.tsx`, `src/controls.tsx`: the screen
- `App.test.tsx`: the screen alone, with `nsh test`. `tests/sample_client.rs` at the repository's root runs the app
  against a real host

It uses only [what `xshell-link` offers any app](../../docs/reference/link.md).
