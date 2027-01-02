# link.xshell Glossary

link.xshell is the connectivity layer of App X Shell: it lets a person's own devices find, trust and talk to each other
from inside the apps they use.

## Language

### Roles

**Host**:
The role of an app, or of a program of its own without a screen, that keeps a roster, accepts pairing and accepts
connections.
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

**Pairing code**:
A text by which a host lets one device pair, once and within a few minutes. Shown as a QR code to scan in the app, and as
text to paste.
_Avoid_: invitation, pairing link, short code, PIN

**Management request**:
A paired device asking a host to list its devices, or to rename or revoke one.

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
What link says to itself between a host and its devices: presence, goodbyes and addresses.

**Stream**:
One ordered flow of bytes inside a connection, carrying the identity of the device at the other end.
_Avoid_: channel, socket

**Request**:
An HTTP request that a device sends to a host, with its answer. Each has a stream of its own.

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
Finding a host that has moved, on the same network, by its announcement.

**Announcement**:
What a host says on its local networks so that its devices find it there: a name only they can work out, and where it is.
_Avoid_: broadcast, advertising

## Relationships

- An **Embedding app** plays **Host**, **Client**, or both
- A **Host** has exactly one **Roster**; a **Device** can be on many rosters and a roster holds many devices
- A **Pairing code** adds one **Device**, once
- A **Revocation** ends every connection of one **Device** to one **Host**, and no other host's
- A connection has one or more **Paths** and carries many **Streams**
- Permissions, push tokens and anything else about a **Device** belong to the **Embedding app**, keyed by its
  **Identity**
