# LinkHost, in TSX

`LinkHost` of `xshell-link`, for [NSH](https://nsh.dev) apps: the app as a host, which a person's other devices connect
to.

## Usage

For an NSH app on a computer that other devices reach: it invites devices to pair, keeps the list of those it trusts,
shows which are online, and answers their requests and streams. It does so while the app runs.

Search terms: xshell-link, nshm, server, serve, answer requests, invite, QR code, pairing link, short code, trusted
devices, device list, online, revoke, unpair, accept streams.

## When not to use

| Need                                                 | Use instead                                                                                                           |
| ---------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------- |
| Join a host and connect to it                        | [`Link`](link.md). An app can use both, and is then two devices                                                       |
| A host that is there when no app is open             | [Host, in Rust](host.md), in a program that always runs                                                               |
| A phone as a host                                    | A computer. A phone's app is reachable only while it is on the screen                                                 |
| Store permissions, push tokens or settings by device | The app's own storage, keyed by `PairedDevice.id`. Delete what belongs to a device that isn't in `devices()` any more |

## API

### Functions

| Name                            | Type                                | Description                                                                                                                                                                                  |
| ------------------------------- | ----------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `LinkHost.start(options)`       | `Promise<void>`                     | Starts this app as a host. On the first start it makes the host's key. When it is running, or starting, already, that one goes on and `options` aren't looked at                             |
| `LinkHost.stop()`               | `Promise<void>`                     | Stops it, and resolves once its devices have been told and `start` can be called again. They stay paired. Invitations end, and `devices` is empty meanwhile                                  |
| `LinkHost.id()`                 | `Promise<string>`                   | This host's identity, which is the `id` its devices know it by                                                                                                                               |
| `LinkHost.serve(handler)`       | `Promise<void>`                     | Answers the devices' [requests](#requests) with `handler`, from now on and in place of the one before. Call it after `start`; until then, and after a `stop`, a request gets status 503      |
| `LinkHost.invite(options?)`     | `Promise<LinkInvitation>`           | Offers to pair one device. With relays, it waits up to 10 seconds for one, so that the link works from elsewhere                                                                             |
| `LinkHost.devices()`            | `Promise<Accessor<PairedDevice[]>>` | The devices that have paired, the first at the front, each with its presence: an accessor that follows every change. Empty until `start` has resolved. Get it once and share it              |
| `LinkHost.rename(device, name)` | `Promise<void>`                     | Changes the name a device is shown by: 1 to 64 characters, none a control character                                                                                                          |
| `LinkHost.revoke(device)`       | `Promise<PairedDevice>`             | Takes a device off the list and closes its connections at once. To come back it has to pair again                                                                                            |
| `LinkHost.accept()`             | `Promise<IncomingStream \| null>`   | The next stream that a device has opened on one of the app's `protocols`; `null` once the host has stopped. Call it in a loop. A stream waits, with its device held back, until the app asks |

### `HostOptions`

| Field              | Type       | Default  | Description                                                                                                                                                                                                                                                          |
| ------------------ | ---------- | -------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `name`             | `string`   | required | What devices show this host as, such as "Aning's Mac". 1 to 64 characters, none a control character                                                                                                                                                                  |
| `relays`           | `string[]` | `[]`     | The relays it can be reached through, as `https` addresses. Without one, only devices that reach this computer directly connect, usually those on the same network                                                                                                   |
| `nextRelays`       | `string[]` | `[]`     | Relays that `relays` will name later. Devices that connect remember them, so that nobody pairs again after [moving to another relay](host.md#moving-to-another-relay). Which relays a host has is set when it starts: to change them, `stop` it and `start` it again |
| `discovery`        | `string`   | none     | The web address of the discovery service, for short codes. The devices need the same one                                                                                                                                                                             |
| `pairingPage`      | `string`   | none     | The page of the app's own site that pairing links lead to: `https`, with no `#`. Without it an invitation is a text to paste                                                                                                                                         |
| `announceLocally`  | `boolean`  | `true`   | Whether paired devices on the same network [can find this computer](local-network.md) when its address has changed                                                                                                                                                   |
| `managedByDevices` | `boolean`  | `true`   | Whether paired devices may [manage this host](link.md#functions): list its devices, invite, rename and revoke. A lost phone can then be revoked from any other device, and whoever holds an unlocked one can manage too                                              |
| `protocols`        | `string[]` | `[]`     | The app's own protocols, for `accept`, such as `"xshell/my-app/1"`                                                                                                                                                                                                   |

### `InvitationOptions`

| Field     | Type      | Default | Description                                                                                                                                                |
| --------- | --------- | ------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `minutes` | `number`  | `5`     | How long it lasts: at most 60, and 10 with a code                                                                                                          |
| `code`    | `boolean` | `false` | Whether it has a [short code](short-code.md) too. Ask for one only when the person does: each opens a second way in, at which anyone can guess three times |

### `LinkInvitation`

| Name           | Type                            | Description                                                                                                                                                                                      |
| -------------- | ------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `link`         | `string`                        | [The pairing link](pairing.md#the-link), or the ticket alone without a `pairingPage`. Show it as a QR code and as text to copy. Whoever sees it first can use it, so keep it out of logs         |
| `code`         | `string \| null`                | The short code, as `"4821 5932 0718"`, when it was asked for                                                                                                                                     |
| `expires`      | `Date`                          | When it stops working                                                                                                                                                                            |
| `localOnly`    | `boolean`                       | Whether the host was on no relay when it made the link, which then works only for a device that reaches this computer directly. Say so beside the link                                           |
| `paired()`     | `Promise<PairedDevice \| null>` | Waits until a device has paired with it; `null` when it has ended unused. The device comes online a little later                                                                                 |
| `codeVoided()` | `Promise<boolean>`              | Waits until the code stops working. `true` when three wrong ones were tried: say so, and that the link still works. `false` when the whole invitation has ended, and at once when it has no code |
| `cancel()`     | `void`                          | Ends it now. A device whose pairing has already begun still gets in                                                                                                                              |

Letting go of an invitation changes nothing: it stays good until it is used, expires, is cancelled or the host stops.

### `PairedDevice`

| Field        | Type                                                                 | Description                                                                                                                                                                           |
| ------------ | -------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `id`         | `string`                                                             | The device's identity. Use it to name the device in code                                                                                                                              |
| `name`       | `string`                                                             | Shown to people. The device chose it, until `rename`                                                                                                                                  |
| `platform`   | `"android" \| "ios" \| "linux" \| "macos" \| "windows" \| "unknown"` | Its system, as it said                                                                                                                                                                |
| `joined`     | `Date`                                                               | When it paired, to the second                                                                                                                                                         |
| `lastOnline` | `Date \| null`                                                       | When a connection of its last began or ended; `null` when it hasn't connected since it paired                                                                                         |
| `presence`   | `DevicePresence`                                                     | `{ state: "online", path, roundTrip }` as in [`HostPresence`](link.md#hostpresence), or `{ state: "offline" }`. A device that vanished without a goodbye is offline within 15 seconds |

### Requests

`handler` is `(request: Request, device: PairedDevice) => Response | Promise<Response>`, with NSH's own `Request` and
`Response`. Many run at once.

- **`device` is who asks.** It has paired; what it may do is the app's to say. Take it from there and never from a header
  or the body, which a device can fill with anything.
- The request's body is read as the app asks for it, and a device that sends faster than that is held back, alone.
- The answer's body can be a `ReadableStream`. That is how a host goes on telling a device something.
- `request.signal` aborts when the device gives the request up or is gone, and the answer's stream is then cancelled. Stop
  what was only for it.
- When `handler` throws, the device gets status 500, and the error is reported as one that nobody caught.
- `request.url` has a host in it that means nothing. Look at its path and query.

### `IncomingStream`

| Field      | Type           | Description                                                    |
| ---------- | -------------- | -------------------------------------------------------------- |
| `device`   | `PairedDevice` | Who opened it                                                  |
| `protocol` | `string`       | Which of the app's `protocols` it is on                        |
| `stream`   | `LinkStream`   | The two flows of bytes, as [at the client](link.md#linkstream) |

### Errors

Every failure is an `Error` with a `code`, as [with `Link`](link.md#errors).

| `code`                                                          | From                               | When                                                                                                                      |
| --------------------------------------------------------------- | ---------------------------------- | ------------------------------------------------------------------------------------------------------------------------- |
| `ERR_LINK_START`                                                | `start`                            | The host can't start: a [`StartError`](host.md#starterror), a relay that is no address, or an NSH app with no data folder |
| `ERR_LINK_NOT_STARTED`                                          | all but `start`, `stop`, `devices` | No host runs                                                                                                              |
| `ERR_LINK_NO_DISCOVERY`                                         | `invite`                           | A code was asked for, and `start` was given no `discovery`                                                                |
| `ERR_LINK_NO_RELAY`                                             | `invite`                           | A code was asked for, and the host is on no relay                                                                         |
| `ERR_LINK_NO_FREE_CODE`                                         | `invite`                           | Every place that was tried in the discovery service is taken. All are free again at the next full hour                    |
| `ERR_LINK_DISCOVERY_UNREACHABLE`                                | `invite`                           | A code was asked for, and the discovery service didn't take it                                                            |
| `ERR_LINK_UNKNOWN_DEVICE`                                       | `rename`, `revoke`                 | No paired device has this identity                                                                                        |
| `ERR_LINK_INVALID_NAME`                                         | `rename`                           | The name is empty, too long, or has a control character                                                                   |
| `ERR_LINK_NOT_SAVED`                                            | `rename`, `revoke`                 | The list of devices couldn't be written, and nothing has changed                                                          |
| `ERR_LINK_NOT_PAIRED`, `ERR_LINK_INTERRUPTED`, `ERR_LINK_ENDED` | a request's body, a stream         | As [at the client](link.md#errors)                                                                                        |

## What the app has to do

The package shows nothing, so these are the app's:

- **Say who can use an invitation**: whoever sees it, until it ends. Show `link` only when the person asks for it.
- **List the devices with their presence**, and let the person revoke one, after a question.
- **Let the person choose the relay**, so that they can host their own. The package names none.
- **Say that it ends with the app**, or keep the app open: devices reach it only while it runs.

## Examples

Start, answer requests, and list the devices:

```tsx
import { mount, Text, View } from "nsh";
import { LinkHost } from "xshell-link";

const devices = await LinkHost.devices();
await LinkHost.start({ name: "Aning's Mac", relays: ["https://relay.example.com"] });
await LinkHost.serve(async (request, device) => {
  const { pathname } = new URL(request.url);
  if (request.method === "POST" && pathname === "/notes") {
    return Response.json({ from: device.name, text: await request.text() }, { status: 201 });
  }
  return new Response(null, { status: 404 });
});

mount(() => (
  <View class="flex-1 justify-center p-6 bg-background">
    <Each of={devices()} key={(device) => device.id}>
      {(device) => (
        <Text class="text-foreground">
          {device().name}: {device().presence.state}
        </Text>
      )}
    </Each>
  </View>
));
```

Invite a device, and hear when it has joined:

```ts
import { LinkHost } from "xshell-link";

export async function invite(show: (link: string) => void) {
  const invitation = await LinkHost.invite({ minutes: 5 });
  show(invitation.link);
  const device = await invitation.paired();
  return device ? `${device.name} has joined` : "Nobody has used the link";
}
```

Answer streams on a protocol of the app's own, which `start` was given in `protocols`:

```ts
import { type IncomingStream, LinkHost } from "xshell-link";

export async function takeStreams() {
  for (let next = await LinkHost.accept(); next; next = await LinkHost.accept()) void echo(next);
}

async function echo({ stream }: IncomingStream) {
  for (let bytes = await stream.read(); bytes; bytes = await stream.read()) await stream.send(bytes);
  await stream.finish();
}
```

## Where it keeps its files

In the folder `link-host` in the NSH app's data folder (`process.dataDir`): the key and the list of devices, as [a host in
Rust](host.md#the-state-folder) keeps them. `Link` has a folder and a key of its own.

## Permissions

As [with `Link`](link.md#permissions). A firewall on the computer may ask the person whether the app may accept
connections; without a yes, devices reach it through a relay only.

## Testing an app that uses it

As [with `Link`](link.md#testing-an-app-that-uses-it): `nsh test` gives the app a stand-in for `LinkHost.start`, and
[`tests/sample_client.rs`](../../tests/sample_client.rs) runs an app as a host against real devices.
