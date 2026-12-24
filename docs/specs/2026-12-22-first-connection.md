# First connection

2026-12-22. Its two open questions were settled on 2026-12-24 (below). This is milestone M0 in
[ARCHITECTURE](../ARCHITECTURE.md#milestones).

## Why

Every app that embeds link depends on one thing: a phone away from home reaching a program on a computer. Until that
works on real networks, nothing built on link can be trusted to.

## Goal

A person pairs a phone with a computer once, by scanning a QR code, and from then on the sample app on the phone
exchanges messages with the sample host on the computer from anywhere: over mobile data through the Singapore relay or
a direct path, and directly on the same Wi-Fi. The app always shows whether the host is online and which path it uses.
The sample host needs no screen and runs on Linux and in Docker.

## Out of scope

- The connection UI (M1); the sample client has only what it needs to show the criteria
- Discovery: mDNS and our own discovery service (M1), and pairing by short code, which needs it
- DSH Shell, or any other app
- The browser, file transfer, staying connected in the background, push
- A self-hosting guide

## Acceptance criteria

- [ ] **A phone owner** starts the sample host in a terminal, scans its QR code with the phone's own camera, agrees to
      join in the sample client, and **sees** the computer in the list, online. _(manual, iOS and Android)_
  - Example: the host is named "Home computer" → the list shows "Sample · Home computer, online"
- [ ] **A phone owner** turns Wi-Fi off, sends a message over mobile data, and **sees** the host's answer. _(manual, iOS
      and Android; automated over a test relay)_
  - Example: "hello" → "hello, from Home computer"
- [ ] **A phone owner** opens a two-way stream and **sees** the host's lines arrive while a request sent meanwhile is
      answered at once. _(automated)_
  - Example: the host counts 1, 2, 3 once a second; "hello" sent after 2 is answered before 3
- [ ] **A phone owner** joins the computer's Wi-Fi and **sees** the path change from relayed to direct. _(manual)_
  - Example: "relayed, 48 ms" → "direct, 4 ms"
- [ ] **A phone owner** stops the sample host with Ctrl-C and **sees** it go offline at once; when its network cable is
      pulled instead, within the time M0a settles. _(automated; manual for the cable)_
  - Example: Ctrl-C → "offline" within a second; cable → "offline" within 15 seconds
- [ ] **A server owner** runs the sample host in Docker with a volume for its state, recreates the container, and
      **sees** the paired phone connect without pairing again. _(automated on Linux)_
- [ ] **A person with a used or expired QR code** scans it and **sees** that the invitation is no longer valid, and isn't
      added. _(automated)_
  - Example: scanning the same code with a second phone → "This invitation has already been used"
- [ ] **A device owner** revokes the phone from another paired device, and the phone **sees** its connection end and
      can't reconnect. _(automated)_
- [ ] **A stranger who knows the host's identity** connects without being on the roster, and **sees** the connection
      closed before any message is read. _(automated)_
- [ ] **A computer owner** copies the link the sample host prints, pastes it into the sample client on another computer,
      and **sees** the host in the list. _(automated)_
  - Example: a server reached over SSH prints the link → pasted on a laptop → "Sample · Home server, online"
- [ ] **A phone owner without the sample client** scans the QR code and **sees** a page that says which app to install.
      _(manual, iOS and Android)_
- [ ] **A person who opens a pairing link someone sent them** is asked before joining, declines, and **sees** no new host
      in the list. _(automated)_
- [ ] **A server owner** whose key file others can read starts the host and **sees** it refuse. _(automated)_
  - Example: mode 644 → "The key file can be read by other users. Set its mode to 600"

## Changes

2026-12-24, settling the two questions this spec opened with:

- How a device with only the short code finds the host: through the discovery service, so the short code moves to M1
  ([0017](../decisions/0017-short-code-through-discovery.md)). Its criterion left this spec; pasting the link came in.
- How a phone scans the QR code: with its own camera, which opens the app through a web link
  ([0016](../decisions/0016-pairing-link.md)). Whether every Android camera does is measured in M0a; where one doesn't,
  the page brings the person on into the app.

## Open questions

None.
