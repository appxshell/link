# Identity and pairing

How a device gets a name, how a host comes to trust it, and how that trust ends.

## Identity

- On first start, an embedding app makes one iroh `SecretKey` (Ed25519). Its public key, iroh's `EndpointId`, is the
  device's identity.
- Two apps on one computer are two identities.
- The key is kept in the system's key storage: Keychain on macOS and iOS, Keystore on Android, DPAPI on Windows, Secret
  Service on Linux.
- **Without a keychain** (headless Linux, Docker), the key is a file only the user can read: folder mode 700,
  file mode 600. With wider permissions, the host refuses to start. This is the one way built so far, with keys an app
  supplies; the system's key storage waits for M0a. The embedding program can instead supply the key from systemd
  credentials or a Docker secret. In Docker the folder belongs on a persistent volume, or the host becomes a new identity
  and every device must pair again. Encrypting the file comes later
  ([0010](../decisions/0010-headless-key-storage.md)).

iroh needs the key's bytes in memory, and Android's Keystore doesn't hand back keys it holds. So Android is expected to
keep a wrapping key in the Keystore and the encrypted identity beside it; M0a confirms it.

## Roster

Each host keeps its own roster, and nothing else decides who may connect.

| Field       | What it is                          |
| ----------- | ----------------------------------- |
| Identity    | The device's `EndpointId`           |
| Name        | Shown to people; can be changed     |
| Platform    | The device's system                 |
| Joined      | When it paired                      |
| Last online | When the host last had it connected |

- Only these fields. What an app keeps about a device (permissions, push tokens) it stores itself by identity, and on
  start compares with the device list to drop what belongs to devices no longer there.
- A device can be on many hosts' rosters: several computers, or several apps on one computer. Rosters are never merged
  or shared, so there is nothing to reconcile between hosts, and a compromised host affects only its own.
- Only the running host reads and writes the roster file, and a second host on the same folder is refused. The file has
  the key's protection: whoever could write it could add a device. Its format is in the
  [reference](../reference/host.md#rosterjson).

A client keeps the mirror image, its joined hosts: each host's identity, name and last known address, in the same kind of
file ([format](../reference/client.md#hostsjson)).

## Pairing

An invitation is made by the host, works once and expires after a few minutes, an hour at most. The host keeps it in
memory, so a restart ends it.

Whatever form it takes, the device connects on `xshell/link/pair/1` and proves it holds the invitation; the host then
writes the device into its roster and uses the invitation up.

**By pairing link.** An invitation is first of all a ticket: the host's address (relay URL and direct addresses) and a
one-time secret. The host puts the ticket in a link to a page on the embedding app's own site, after the `#`:

```
https://<the app's site>/pair#<ticket>
```

The exact link, ticket and messages are in the [reference](../reference/pairing.md).

One link serves two ways of handing it over ([0016](../decisions/0016-pairing-link.md)):

- **Scanned.** The QR code holds the link. The phone's own camera reads it and the system opens the app, because the
  app's site names the app as its own (Universal Links on iOS, App Links on Android). link needs no camera permission.
- **Pasted.** The host also gives the link as a line of text, for a computer or any device without a camera.

What makes it work and keeps it safe:

- **The embedding app claims the link**: its site and path in `nsh.json` `"links"`, and two files on the site that name
  the app and its signing identity. It tells link the page's address.
- **The page is the fallback.** Where the app isn't installed, or the system opens the browser anyway, the page says
  what to install and has a button that copies the link, to paste in the app. On Android another button opens the app by
  its package name. Neither uses a scheme of the app's own, which another app could register too.
- **The site never receives the ticket.** Browsers don't send what follows the `#`. Scripts on the page can read it, so
  the page loads none from elsewhere and sends nothing.
- **A link never pairs by itself.** Anyone can make one that leads to their own host, so the app asks the person before
  it joins.
- **An app without a site still pairs**: its hosts give the ticket alone, to paste. A client takes either.
- Whoever sees the link first can use it. It works once and for a few minutes, so send it only to yourself.

Whether an Android phone's camera opens the app directly is [to be measured](evidence.md#to-measure-in-m0a).

**By short code, from M1.** A few digits to type where nothing can be scanned or pasted. The host leaves its address
with the [discovery service](relay.md#discovery) for as long as the invitation lasts, and the device looks it up there
([0017](../decisions/0017-short-code-through-discovery.md)). The two then prove to each other that they know the code's
six secret digits with a PAKE, such as SPAKE2, so listening in or guessing offline gains nothing, and a few wrong tries
void the invitation. The secret digits never decide where to look, since anyone can search the discovery service; the
digits that do come on top of the six. None of this has been tried, and the details are
[still open](evidence.md#still-open).

**Without a screen.** A headless host prints the QR code and the link in its terminal, and from M1 the short code.
Everything after that (listing, renaming, revoking) happens in the interface of a device already paired
([0009](../decisions/0009-headless-pairing.md)).

**On the same computer.** When a desktop app starts its own host, the two exchange an invitation's secret at launch
and nobody scans anything. From then on the desktop app is a client like any other.

```mermaid
sequenceDiagram
  participant D as Device (client)
  participant H as Host
  H->>H: Make an invitation (one use, a few minutes)
  H-->>D: Pairing link, scanned or pasted: address and one-time secret
  D->>D: Ask the person whether to join
  D->>H: Connect on xshell/link/pair/1
  D->>H: Present the secret, name and platform
  H->>H: Check it, add the device to the roster, use the secret up
  H->>D: Paired, with the host's name
  D->>H: Later connections pass the roster check
```

## Managing devices

In the first version, every paired device may invite devices, rename them and revoke them. Requests travel over the
control protocol and `link-core` carries them out, so an app writes nothing for them. Before each, `link-core` asks the
host's management policy, which allows all unless the app supplies its own
([0011](../decisions/0011-any-paired-device-manages.md)).

## Revocation

Revoking a device takes it off the roster, closes its open connections at once and refuses new ones. `link-core` then
tells the embedding app, with the device's identity and name, so it can delete what it kept for that device.
