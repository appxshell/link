# Identity and pairing

How a device gets a name, how a host comes to trust it, and how that trust ends.

## Identity

- On first start, an embedding app makes one iroh `SecretKey` (Ed25519). Its public key, iroh's `EndpointId`, is the
  device's identity.
- Two apps on one computer are two identities.
- The key is kept in the system's key storage: Keychain on macOS and iOS, Keystore on Android, DPAPI on Windows, Secret
  Service on Linux.
- **Without a keychain** (headless Linux, Docker), the key is a file only the user can read: folder mode 700, file mode 600. With wider permissions, the host refuses to start. The embedding program can instead supply the key from systemd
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
- Only the running host reads and writes the roster file.

A client keeps the mirror image, its joined hosts: each host's identity, name and last known address.

## Pairing

An invitation is made by the host, works once and expires after a few minutes.

**By QR code.** The QR code holds a ticket: the host's address (relay URL and direct addresses) and a one-time secret.
The device scans it, connects on `xshell/link/pair/1`, and presents the secret. The host writes the device into its
roster and uses the secret up.

**By short code.** For a host without a screen, or a device without a camera, the host also gives six digits. The two
sides prove to each other that they know the code with a PAKE, such as SPAKE2, so listening in or guessing offline
gains nothing, and a few wrong tries void the invitation. How a device that has only the six digits finds the host is
[still open](evidence.md#still-open).

**Without a screen.** A headless host prints the QR code and the short code in its terminal. Everything after that
(listing, renaming, revoking) happens in the interface of a device already paired
([0009](../decisions/0009-headless-pairing.md)).

**On the same computer.** When a desktop app starts its own host, the two exchange an invitation's secret at launch
and nobody scans anything. From then on the desktop app is a client like any other.

```mermaid
sequenceDiagram
  participant D as Device (client)
  participant H as Host
  H->>H: Make an invitation (one use, a few minutes)
  H-->>D: QR code: address and one-time secret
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
