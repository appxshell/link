# link.xshell Glossary

link.xshell is the connectivity layer of App X Shell: it lets a person's own devices find, trust and talk to each other
from inside the apps they use.

## Language

### Roles

**Host**:
The role of an always-on program that keeps a roster, accepts pairing and accepts connections.
_Avoid_: server (the app's program), node, link program

**Client**:
The role of an app on another device that joins hosts and connects to them. In Chinese, 接入端.
_Avoid_: guest, peer

**Embedding app**:
The app or program that contains link and plays one of its roles. link never names one.

**Device**:
One installation of an embedding app, known by its identity. Two apps on one phone are two devices.
_Avoid_: machine, user

### Trust

**Identity**:
A key pair made on first start. The public key names the device; there is nothing else to sign in with.
_Avoid_: account, user id

**Key store**:
The place an embedding app's secret key is kept.

**State folder**:
The folder an embedding app gives link for its files. Only the user running the app can open it.
_Avoid_: config folder, data directory

**Roster**:
A host's own list of the devices it trusts: identity, name, platform, when it joined, when it was last online.
_Avoid_: allowlist (that is a relay setting), device group, contacts

**Joined hosts**:
A client's own list of the hosts it has paired with.
_Avoid_: roster

**Pairing**:
How a device gets onto a host's roster.
_Avoid_: login, registration

**Invitation**:
A host's one-time offer to pair, good for a few minutes. It is handed over as a pairing link or a short code.
_Avoid_: pairing code

**Ticket**:
What a device needs to use an invitation: the host's address and a one-time secret.

**Pairing link**:
A web link of the embedding app's own site that carries a ticket. Shown as a QR code to scan, and as text to paste.
_Avoid_: deep link, pairing text

**Pairing page**:
The page a pairing link opens when the app doesn't.

**Short code**:
The form of an invitation a person types: digits only. The first ones name a place, the rest are its secret.
_Avoid_: PIN, password

**Place**:
Where in the discovery service a host leaves word of itself for as long as a short code lasts.
_Avoid_: slot, channel, room

**Management request**:
A paired device asking a host to invite, rename or revoke a device.

**Management policy**:
A host's answer to who may make management requests.

**Revocation**:
Taking a device off a roster, which also ends its connections.
_Avoid_: block, logout

### Connections

**App protocol**:
What an embedding app says over link, defined by the app and carried unchanged.
_Avoid_: product protocol, link protocol

**Control protocol**:
What link says to itself between a host and its devices: presence, goodbyes, device details, management requests.

**Stream**:
One ordered flow of bytes inside a connection, carrying the identity of the device at the other end.
_Avoid_: channel, socket

**Request**:
One stream used once: bytes sent, bytes answered.

**Path**:
The way a connection's data travels now: direct, or relayed.
_Avoid_: route, mode

**Presence**:
Whether a host is reachable now, as its devices see it.

**Goodbye**:
A host telling its devices it is about to stop or sleep.

### Services

**Relay**:
A server that introduces two devices and forwards their encrypted data when no direct path opens.
_Avoid_: proxy, gateway

**Link Relay**:
The public relay App X Shell runs, and the deployment anyone can use to run their own.

**Relay list**:
The relays a device may use.

**Discovery**:
Finding a host whose address isn't known: one that has moved, or one a person has only a short code for. On the same
network by its announcement, elsewhere by the discovery service.

**Announcement**:
What a host says on its local networks so that its devices find it there: a name only they can work out, and where it is.
_Avoid_: broadcast, advertising

### Interface

**Connection UI**:
The ready-made interface for pairing, joined hosts and connection status that embedding apps show.

## Relationships

- An **Embedding app** plays **Host**, **Client**, or both
- A **Host** has exactly one **Roster**; a **Device** can be on many rosters and a roster holds many devices
- An **Invitation** adds one **Device**, once
- A **Revocation** ends every connection of one **Device** to one **Host**, and no other host's
- A connection has one or more **Paths** and carries many **Streams**
- Permissions, push tokens and anything else about a **Device** belong to the **Embedding app**, keyed by its
  **Identity**
