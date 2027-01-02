# Identity and pairing

How a device gets a name, how a host comes to trust it, and how that trust ends.

## Identity

- On first start, an embedding app makes one iroh `SecretKey` (Ed25519). Its public key, iroh's `EndpointId`, is the
  device's identity.
- Two apps on one computer are two identities.
- The key is kept in the system's key storage: Keychain on macOS and iOS, Keystore on Android, DPAPI on Windows, Secret
  Service on Linux.
- **Without a keychain** (headless Linux, Docker), the key is a file only the user can read: folder mode 700, file mode 600. With wider permissions, the host refuses to start. This is the one way built so far, with keys an app supplies;
  the system's key storage waits for M0a. The embedding program can instead supply the key from systemd credentials or a
  Docker secret. In Docker the folder belongs on a persistent volume, or the host becomes a new identity and every
  device must pair again. Encrypting the file comes later ([0010](../decisions/0010-headless-key-storage.md)).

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

A client keeps the mirror image, its joined hosts: each host's identity, name and last known address, in the same kind
of file ([format](../reference/client.md#hostsjson)).

## Pairing

There is one way to pair ([0023](../decisions/0023-one-pairing-code.md)): the host makes a **pairing code**, and the app
on the other device reads it. A code works once and expires after a few minutes, an hour at most. The host keeps it in
memory, so a restart ends it.

The code is a text that holds the host's address (relay URL and direct addresses) and a one-time secret. The exact text
and messages are in the [reference](../reference/pairing.md). It is handed over in one of two ways, with the same text:

- **Scanned.** The host shows it as a QR code, and the person scans it from inside the app. link hands over text and asks
  for no camera: how an app scans is its own.
- **Copied.** Under the QR code the host shows the text, for a computer or any device without a camera.

The device then connects on `xshell/link/pair/1` and presents the secret; the host writes the device into its roster and
uses the code up.

What keeps it safe:

- **Whoever sees the code first can use it.** It works once and for a few minutes, so a host shows one only when the
  person asks, and the person shows it to nobody else.
- **Pairing starts in the app, by the person's own act.** Anyone can make a code that leads to their own host, so an app
  pairs only with what the person has just scanned or pasted there, never with a code that came from outside, such as in
  a link that opened it. That act is the consent, and nothing asks again.
- **No server takes part** but the relay, which sees neither the code nor what the two say.

**Without a screen.** A headless host prints the QR code and the text in its terminal. Everything after that (listing,
renaming, revoking) happens in the interface of a device already paired ([0009](../decisions/0009-headless-pairing.md)).

**On the same computer.** An interface in the host's own process is no device: it pairs with nothing and uses the host
directly. Where the host is another program on that computer, that program can hand the app a code itself, and nobody
scans anything. From then on the app is a client like any other.

```mermaid
sequenceDiagram
  participant D as Device (client)
  participant H as Host
  H->>H: Make a pairing code (one use, a few minutes)
  H-->>D: The code, scanned or pasted in the app: address and one-time secret
  D->>H: Connect on xshell/link/pair/1
  D->>H: Present the secret, name and platform
  H->>H: Check it, add the device to the roster, use the secret up
  H->>D: Paired, with the host's name
  D->>H: Later connections pass the roster check
```

## Managing devices

In the first version, every paired device may list the host's devices, rename them and revoke them. A new device pairs at
the host itself, where the code is shown. Requests travel over a
protocol of their own, `xshell/link/manage/1`, and link carries them out, so an app writes nothing for them. Before each, link asks the
host's management policy: every paired device, nobody, or whom the app's callback lets
([0011](../decisions/0011-any-paired-device-manages.md)). The messages are in [the reference](../reference/manage.md).

## Revocation

Revoking a device takes it off the roster, closes its open connections at once and refuses new ones. The app
deletes what it kept for devices that are no longer on the roster, on its start and whenever the host says that something
changed ([0021](../decisions/0021-hosts-in-apps.md)).
