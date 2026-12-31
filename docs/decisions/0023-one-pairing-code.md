# 0023 One pairing code, scanned in the app

2026-12-31. Accepted. Supersedes [0016](0016-pairing-link.md), [0017](0017-short-code-through-discovery.md) and
[0019](0019-twelve-digit-short-code.md), and what [0009](0009-headless-pairing.md) says of a short code. Devices no longer
invite others, which narrows [0011](0011-any-paired-device-manages.md).

## Context

A device could pair by a web link that opened the app, by the same link pasted, and by a short code of twelve digits. The
link asked of every embedding app a website, a page and two files on it, and a question before joining, since any site
could open the app with one. The short code asked for a second server beside the relay, a second endpoint on the host and
a proof of its own. None of it was running for anyone yet.

## Decision

- A host makes one thing to pair with: a pairing code, a text with its address and a one-time secret. It shows it as a QR
  code, with the text below to copy.
- The other device scans it, or pastes it, inside the app, and is paired. link's packages take text; the camera is the app's.
- No links that open the app, no pairing page, no short code, no discovery service, no question before joining.
- A code is made at the host only. Paired devices still list, rename and revoke devices from where they are.

## Why

One way is less to explain, to build into every app and to get wrong. The relay is then the only server anyone has to
run. A code that is read only inside the app, by the person's own act, needs no question to protect them from a link that
someone sent.

The price:

- Every app that wants to scan asks for the camera, and needs a package for it. Those for NSH are new. An app without one
  still pairs by pasting.
- A device with neither a camera nor a way to paste, such as a phone without its camera, can't pair.
- A phone without the app gets no page that says what to install.
- A new device can't be let in from afar: someone has to see the host's screen or terminal.
- A device elsewhere that missed the host's move to another relay pairs again.

## Turned down

- The short code as an option: a second server and most of the pairing code, for a case that pasting covers mostly.
- The link beside the code: the two files and the question would stay for every app that offers it.
- A scanner in link: it would bring a camera permission to every app, and a screen
  ([0020](0020-two-packages-no-screens.md)).
