# 0016 The QR code holds a web link of the app's own site

2026-12-24. Superseded by [0023](0023-one-pairing-code.md).

## Context

A phone pairs by scanning a host's QR code, but NSH offers no scanner: its camera module takes a single photo. So
something else has to read the code and bring the ticket into the app. A computer, often without a camera, needs a way
that isn't scanning.

## Decision

An invitation is handed over as a web link to a page on the embedding app's own site, with the ticket after the `#`.
The QR code holds that link, and the same link is given as text to paste. The app claims it with Universal Links and
App Links, which NSH supports through `"links"` in `nsh.json`. Without the app, the page opens instead.

## Why

A paired device can do whatever its host allows, so the ticket must reach the right app. The system hands a web link
only to an app that the link's own site names. The phone's camera does the scanning, so no app asks for the camera. On
a phone without the app, the person gets a page that says what to do.

The price is paid by every embedding app: a site, two files on it that name the app and its signing identity, and on
iOS a provisioning profile that grants Associated Domains. An app that has none still pairs by pasting a ticket.

## Turned down

- A link in the app's own scheme: nothing to host, but any app can register the same scheme, and Apple leaves
  undefined which of them opens. A user has also reported that Android's camera doesn't open such links
  ([expo/expo#33165](https://github.com/expo/expo/issues/33165)).
- Taking a photo inside the app and reading the code from it: works without a site, but takes more steps and the
  camera permission.
- A live scanner inside the app: native code of our own for iOS and Android. It can be added later and would read the
  same link.

## Not tried yet

Whether Android's camera apps hand the link straight to the app. If some don't, the page's buttons bring the person on
into the app. M0a measures both ([Evidence](../design/evidence.md#to-measure-in-m0a)).
