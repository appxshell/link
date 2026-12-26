# Link, in TSX

`Link` of `xshell-link`, for [NSH](https://nsh.dev) apps. So far it plays the client only.

## Usage

For the app on a person's other device, written with NSH: it joins hosts with a pairing link, remembers them, shows
which are online and by which path, and sends them requests. The app is on one of five systems (Android, iOS, Linux, macOS, Windows); the browser isn't one of them.

Search terms: xshell-link, nshm, join, pair, scan, paste a link, open the app from a link, request, joined hosts, forget
a host, online, offline, presence, latency, direct, relayed.

## When not to use

| Need                                                    | Use instead                                                                                                                                                       |
| ------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Accept devices and decide who is trusted                | [Host, in Rust](host.md). A host in TSX isn't there yet                                                                                                           |
| A stream that stays open, or an answer over 16 MiB      | [`Client::connect`, in Rust](client.md). TSX has requests only                                                                                                    |
| Ready-made screens for pairing and for the joined hosts | Nothing yet: the [connection UI](../design/interfaces.md#connection-ui) comes in M1. The [sample client](../../examples/client/README.md) shows how to write them |

## API

### Functions

| Name                                    | Type                              | Description                                                                                                                                                                                                                         |
| --------------------------------------- | --------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `Link.start(options)`                   | `Promise<void>`                   | Starts this device as a client. On the first start it makes the device's key. When it is already running, or starting, that one goes on and `options` aren't looked at, so an app can call it at module level                       |
| `Link.hosts()`                          | `Promise<Accessor<JoinedHost[]>>` | The hosts this device has joined, the first joined at the front, each with its presence: an accessor that follows every change. Empty until `start` has resolved. Get it once and share it                                          |
| `Link.hostOf(link)`                     | `string`                          | The identity of the host a pairing link leads to, at once and without asking anyone: to check what a person pasted, and to tell a host already joined. Throws when it is no pairing link                                            |
| `Link.pair(link)`                       | `Promise<JoinedHost>`             | Joins the host that made the link. Ask the person before calling it: anyone can make a link that leads to their own host. Calling it again with the same link is safe when the first answer was lost                                |
| `Link.request(host, protocol, message)` | `Promise<Uint8Array>`             | Sends `message`, a `Uint8Array`, to the joined host with the identity `host` on one of the app's protocols, such as `"xshell/my-app/1"`, and resolves with the whole answer, up to 16 MiB. It waits as long as the connection lasts |
| `Link.forget(host)`                     | `Promise<JoinedHost>`             | Takes a host off the list. The host keeps this device on its roster until someone revokes it there                                                                                                                                  |

A pairing link is taken as [`PairingLink`](client.md#pairinglink) reads it: the ticket alone will do, and spaces and
line breaks in it are dropped.

### `ClientOptions`

| Field    | Type       | Default  | Description                                                                                                                                                                            |
| -------- | ---------- | -------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `name`   | `string`   | required | What hosts show this device as, such as "Aning's phone". 1 to 64 characters, none a control character                                                                                  |
| `relays` | `string[]` | `[]`     | Relays of the app's own, as `https` addresses, for this device to be reached at. Without any it still reaches a host through the host's relay, whose address comes in the pairing link |

### `JoinedHost`

| Field      | Type           | Description                                          |
| ---------- | -------------- | ---------------------------------------------------- |
| `id`       | `string`       | The host's identity. Use it to name the host in code |
| `name`     | `string`       | Shown to people. The host chose it                   |
| `joined`   | `Date`         | When this device paired with it, to the second       |
| `presence` | `HostPresence` | Whether it can be reached now, and by which path     |

### `HostPresence`

Branch on `state`. When each holds, and for how long, is as [in Rust](client.md#presence).

| `state`      | Other fields                                                                   | Meaning                                                                        |
| ------------ | ------------------------------------------------------------------------------ | ------------------------------------------------------------------------------ |
| `connecting` |                                                                                | This device has just begun to look for it                                      |
| `online`     | `path`: `"direct"` or `"relayed"`; `roundTrip`: a whole number of milliseconds | It answers                                                                     |
| `offline`    |                                                                                | It can't be reached. This device goes on looking, and a request is worth a try |
| `notPaired`  |                                                                                | It doesn't trust this device any more, which has to pair again                 |

### Errors

Every failure is an `Error` with a `code`. Branch on the code; the message is English, for logs, and may change. That of
`ERR_LINK_START` is a sentence for the person, with the path in it.

| `code`                        | From                        | When                                                                                                                                                                      |
| ----------------------------- | --------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `ERR_LINK_START`              | `start`                     | The client can't start: a [`StartError`](host.md#starterror), a relay that is no address, or an NSH app with no data folder. After it `start` can be called again         |
| `ERR_LINK_NOT_STARTED`        | `pair`, `request`, `forget` | `start` hasn't resolved yet                                                                                                                                               |
| `ERR_LINK_INVALID_LINK`       | `hostOf`, `pair`            | The text is no pairing link, or comes from a newer version                                                                                                                |
| `ERR_LINK_USED`               | `pair`                      | Another device has paired with this link, or this one has and was revoked since                                                                                           |
| `ERR_LINK_EXPIRED`            | `pair`                      | The link wasn't used in time                                                                                                                                              |
| `ERR_LINK_UNKNOWN_INVITATION` | `pair`                      | The host doesn't know this invitation: it was cancelled, or the host has restarted since                                                                                  |
| `ERR_LINK_HOST_FAILED`        | `pair`                      | The host couldn't save the pairing. The link still works                                                                                                                  |
| `ERR_LINK_NOT_UNDERSTOOD`     | `pair`                      | The host's answer makes no sense to this version                                                                                                                          |
| `ERR_LINK_UNREACHABLE`        | `pair`, `request`           | The host didn't answer in time: 30 seconds to pair, 20 to connect for a request. A request's message wasn't sent. Also when the host doesn't speak the request's protocol |
| `ERR_LINK_UNKNOWN_HOST`       | `request`, `forget`         | No joined host has this identity                                                                                                                                          |
| `ERR_LINK_NOT_PAIRED`         | `request`                   | The host doesn't trust this device any more. It has to pair again                                                                                                         |
| `ERR_LINK_INTERRUPTED`        | `request`                   | The connection ended before the whole answer arrived. The host may have acted on the message                                                                              |
| `ERR_LINK_ANSWER_TOO_LONG`    | `request`                   | The answer is over 16 MiB                                                                                                                                                 |
| `ERR_LINK_NOT_SAVED`          | `pair`, `forget`            | The list of joined hosts couldn't be written. After `pair` the host does trust this device: pair again with the same link                                                 |
| `ERR_LINK_FAILED`             | any                         | Anything a later version adds before it has a code of its own                                                                                                             |

## Examples

Start, and list the joined hosts with whether each is online:

```tsx
import { mount, Text, View } from "nsh";
import { Link } from "xshell-link";

const hosts = await Link.hosts();
await Link.start({ name: "Aning's phone" });

mount(() => (
  <View class="flex-1 justify-center p-6 bg-background">
    <Each of={hosts()} key={(host) => host.id}>
      {(host) => (
        <Text class="text-foreground">
          {host().name}: {host().presence.state}
        </Text>
      )}
    </Each>
  </View>
));
```

Join with a link that opened the app, once the person agrees. The app claims its own pairing page in `nsh.json`, as
`"links": [{ "host": "app.example", "paths": ["/pair"] }]`:

```tsx
import { UrlScheme } from "nsh";
import { AlertDialog } from "nsh/base";
import { Link } from "xshell-link";

UrlScheme.on("open", async ({ url }) => {
  const { action } = await AlertDialog.show({
    title: "Join this computer?",
    description: "Only join if you made this link yourself, or trust who sent it.",
    actions: [
      { id: "cancel", label: "Not now", role: "cancel" },
      { id: "join", label: "Join" },
    ],
  });
  if (action === "join") await Link.pair(url);
});
```

Send a request:

```tsx
import { Link } from "xshell-link";

export async function hello(host: string) {
  const answer = await Link.request(host, "xshell/my-app/1", new TextEncoder().encode("hello"));
  return new TextDecoder().decode(answer);
}
```

## Where it keeps its files

In the folder `link` in the NSH app's data folder (`process.dataDir`): the key, and [`hosts.json`](client.md#hostsjson).
Each NSH app has its own. Where a system keeps keys in a store of its own, link doesn't use it yet, so whoever can read
the app's data can read the key.

## Permissions

NSH's `capabilities.network` doesn't cover link, which opens its own sockets. The package brings what the systems ask
for: the sentence iOS and macOS show before an app may talk to devices on the same network
(`NSLocalNetworkUsageDescription`). An app words it for itself by setting the key in its own `nsh.json`.

## Testing an app that uses it

`nsh test` runs an app with no data folder, so `Link.start` fails there. Give it a stand-in with `open`'s `modules`, and
`Link.pair` and `Link.request` too, as the [sample client's test](../../examples/client/App.test.tsx) does.
`Link.hosts()` can't have one, since a stand-in can't return an accessor; it stays an empty list.
