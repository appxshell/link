# Apps as hosts, and hosts managed from devices

2026-12-31. What the two packages offer is in [Interfaces](../design/interfaces.md); this
says in what order it is built and when it is done.

## Why

A person with two computers, or a computer and a phone, should be able to connect them with an NSH app alone. And a host
without a screen can so far be managed only where it runs, though a lost phone has to be revoked from another device.

## Goal

An NSH app on a computer lets a device pair, shows which devices are online, and answers them. A paired device lists the
host's devices, renames and revokes.

## Out of scope

- A host on a phone that stays reachable off the screen
- Letting go and reconnecting as a phone's app leaves the screen and returns: it needs measuring on phones first
- Roles for devices, such as an owner

## Order

Each step is one pull request, with its reference pages and tests, and useful by itself.

| Step                       | What it adds                                                                                                                                                                                                                | Existing peers                                                                                                         |
| -------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------- |
| 1 A host knows its devices | `Host::presence`, `Host::changes`. Presence rests on QUIC's own idle timeout, and link's pings go                                                                                                                           | Both sides have to be from this step on, or a device shows its host offline                                            |
| 2 HTTP                     | `xshell/link/http/1`: `Client::fetch`, `Host::serve`, `Link.fetch`; `request` goes                                                                                                                                          | An older host refuses the protocol                                                                                     |
| 3 Apps as hosts            | `LinkHost`, with `serve` and `accept`; `Link.stop`, `Link.id`. The sample client can also play host                                                                                                                         | Nothing changes for them                                                                                               |
| 4 Managing from devices    | `xshell/link/manage/1`, `HostConfig::management`, the three calls in both packages, a device list in the sample client                                                                                                      | An older host refuses the protocol: the calls fail, the rest works on                                                  |
| 5 One pairing code         | `Host::create_code`, `LinkHost.createCode`, `pair` with a text; the link, its page, the short code and the discovery service go ([0023](../decisions/0023-one-pairing-code.md)). The sample client shows and scans QR codes | A paired device stays paired. A code of an older host is a link, which this one doesn't take; its ticket alone it does |

Then DSH Shell takes the new packages: its server keeps its Rust host, and its app gets a device list from step 4, and both speak HTTP
in place of the lines of JSON they have now.

## Acceptance criteria

- [ ] **A computer owner** opens the sample app as a host, enters its pairing code in the sample app on another computer, and
      both **see** each other online. _(automated; by hand between two computers)_
- [ ] **A device owner** closes the app on the device, and the host **sees** it go offline at once; when the network is cut
      instead, within 15 seconds. _(automated; by hand for the network)_
- [x] **An app developer** answers `Link.fetch`, with a body that streams, and a two-way stream from TSX alone. _(automated)_
- [x] **An app developer** stops a host or a client and starts it again in the same run, and paired devices connect without
      pairing again. _(automated)_
- [x] **An app developer** lets one device send faster than the app reads, and the other devices are still answered.
      _(automated)_
- [x] **A device owner** revokes a lost phone from another device: the phone's connections end at once, and the host's app
      **sees** the phone gone from its list. _(automated)_
- [x] **A host's owner** who turned management off sees every such request refused, and nothing changed. _(automated)_
- [x] **A stranger** who isn't on the roster has the management protocol closed before any request is read. _(automated)_

## Open questions

None.
