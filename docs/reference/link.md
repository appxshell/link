# Link, in TSX

`Link` of `xshell-link`, for [NSH](https://nsh.dev) apps: the app as a client, which joins a person's hosts.

## Usage

For the app on a person's other device, written with NSH: it joins hosts with a pairing link or a short code, remembers
them, shows which are online and by which path, and sends them requests and keeps streams open to them. The app is on
one of five systems (Android, iOS, Linux, macOS, Windows); the browser isn't one of them.

Search terms: xshell-link, nshm, join, pair, scan, paste a link, type a short code, open the app from a link, request,
stream, streaming answer, joined hosts, forget a host, online, offline, presence, latency, direct, relayed.

## When not to use

| Need                                         | Use instead                                                                                   |
| -------------------------------------------- | --------------------------------------------------------------------------------------------- |
| Accept devices and decide who is trusted     | [`LinkHost`](link-host.md) in an NSH app, or a [host in Rust](host.md)                        |
| Screens for pairing and for the joined hosts | Your own, on this. The [sample client](../../examples/client/README.md) has some to copy from |

## API

### Functions

| Name                                | Type                              | Description                                                                                                                                                                                                                                                                                                                                   |
| ----------------------------------- | --------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `Link.start(options)`               | `Promise<void>`                   | Starts this device as a client. On the first start it makes the device's key. When it is already running, or starting, that one goes on and `options` aren't looked at, so an app can call it at module level                                                                                                                                 |
| `Link.stop()`                       | `Promise<void>`                   | Leaves every host, and resolves once `start` can be called again. The hosts stay joined, and `hosts` is empty meanwhile                                                                                                                                                                                                                       |
| `Link.id()`                         | `Promise<string>`                 | This device's identity, which is the `id` its hosts know it by                                                                                                                                                                                                                                                                                |
| `Link.hosts()`                      | `Promise<Accessor<JoinedHost[]>>` | The hosts this device has joined, the first joined at the front, each with its presence: an accessor that follows every change. Empty until `start` has resolved. Get it once and share it                                                                                                                                                    |
| `Link.hostOf(link)`                 | `string`                          | The identity of the host a pairing link leads to, at once and without asking anyone: to check what a person pasted, and to tell a host already joined. Throws when it is no pairing link                                                                                                                                                      |
| `Link.pair(link)`                   | `Promise<JoinedHost>`             | Joins the host that made the link. Ask the person before calling it: anyone can make a link that leads to their own host. Calling it again with the same link is safe when the first answer was lost                                                                                                                                          |
| `Link.find(code)`                   | `Promise<FoundHost>`              | Finds the host that shows a [short code](short-code.md), such as `"4821 5932 0718"`; spaces and hyphens don't matter. Both sides prove the code to each other, and nothing is joined yet: show the person the host's name first. Needs `discovery`. A wrong code uses up one of the three tries that the host's code has                      |
| `Link.fetch(host, path, init?)`     | `Promise<Response>`               | Sends an HTTP request to the joined host with the identity `host`, for what its app serves ([in Rust](host.md#requests), [in TSX](link-host.md#requests)). `path` begins with `/` and may have a query. `init` is what NSH's `fetch` takes: `method`, `headers`, `body`, `signal`. Resolves with a standard `Response` once its head is there |
| `Link.open(host, protocol)`         | `Promise<LinkStream>`             | Opens a two-way stream to a joined host on a protocol of the app's own, such as `"xshell/my-app/1"`, when requests don't fit: both sides speak at will. The host hears of it with the first bytes that are sent, so the app speaks first                                                                                                      |
| `Link.devicesOf(host)`              | `Promise<PairedDevice[]>`         | The [devices](link-host.md#paireddevice) that a joined host trusts, as they are now. This device is among them, by `Link.id()`. Nothing tells of a change: ask again                                                                                                                                                                          |
| `Link.inviteTo(host, options?)`     | `Promise<LinkInvitation>`         | Has a joined host offer to pair one more device. [Options](link-host.md#invitationoptions) and [invitation](link-host.md#linkinvitation) are as at the host. The host holds it, so it stays good when this device goes offline; `paired()` then resolves with `null`                                                                          |
| `Link.renameOn(host, device, name)` | `Promise<void>`                   | Changes the name that a joined host shows a device by                                                                                                                                                                                                                                                                                         |
| `Link.revokeOn(host, device)`       | `Promise<PairedDevice>`           | Takes a device off a joined host's list and has its connections closed at once. It may be this one, whose host is then `notPaired`                                                                                                                                                                                                            |
| `Link.forget(host)`                 | `Promise<JoinedHost>`             | Takes a host off the list. The host keeps this device on its roster until someone revokes it there                                                                                                                                                                                                                                            |

A pairing link is taken as [`PairingLink`](client.md#pairinglink) reads it: the ticket alone will do, and spaces and
line breaks in it are dropped.

**What `fetch` does as the web's does, and what not.** The answer's body can be read as it comes, from `response.body`,
and the host is held back while the app doesn't read. A `ReadableStream` as the request's body is sent as it is read,
with `duplex: "half"`. Aborting the `signal`, or cancelling the body, gives the request up, and the host hears it at once.
Every status resolves, a refusal included, and 503 also means that the host's app serves nothing yet. There are no
cookies, no cache and no redirects followed, so `credentials`, `cache` and `redirect` do nothing. When there is no
answer it rejects with a code [below](#errors), not with a bare `TypeError`.

### `ClientOptions`

| Field       | Type       | Default  | Description                                                                                                                                                                                                                                 |
| ----------- | ---------- | -------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `name`      | `string`   | required | What hosts show this device as, such as "Aning's phone". 1 to 64 characters, none a control character                                                                                                                                       |
| `relays`    | `string[]` | `[]`     | Relays of the app's own, as `https` addresses, for this device to be reached at. Without any it still reaches a host through the host's relay, whose address comes in the pairing link                                                      |
| `discovery` | `string`   | none     | The web address of the discovery service, such as `"https://dns.example.com"`, by which `Link.find` looks for a host. It has to be [the host's](host.md#hostconfig). The service sees this device's IP address whenever a code is looked up |

### `FoundHost`

The host that shows a short code, which it has proved, so its name can be trusted to be that host's.

| Name      | Type                  | Description                                                                                                                                                                           |
| --------- | --------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `name`    | `string`              | Shown to people. The host chose it                                                                                                                                                    |
| `join()`  | `Promise<JoinedHost>` | Joins the host, on the person's yes and while the code lasts. After `ERR_LINK_HOST_FAILED` and `ERR_LINK_NOT_SAVED` it can be called again; after another failure find the host again |
| `leave()` | `void`                | Lets go of the host, on the person's no. The code stays good for another try                                                                                                          |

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

### `LinkStream`

Two flows of bytes, one each way, each in the order it was sent. The streams of an app to one host on one
protocol share a connection, as its requests do, and none waits for another.

| Name          | Type                          | Description                                                                                                                                                                                                                    |
| ------------- | ----------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `send(bytes)` | `Promise<void>`               | Sends a `Uint8Array`, after those of the calls before. Resolves once link has it, which waits while the host reads more slowly than the app sends                                                                              |
| `read()`      | `Promise<Uint8Array \| null>` | Waits for the host's next bytes, at most 64 KiB; `null` once the host has ended its side, or after `close`. While the app doesn't read, the host is held back                                                                  |
| `finish()`    | `Promise<void>`               | Tells the host that nothing more comes, after every `send` before. Reading goes on                                                                                                                                             |
| `close()`     | `void`                        | Gives the stream up, both ways and at once: a person pressed stop. Bytes on their way may be lost, a waiting `read` resolves with `null`, and the host's reading and writing fail. A stream that the app lets go of closes too |

- **`read` gives bytes, not messages.** One message can come in pieces and several can come together. End each with a
  line break, or put its length in front.
- `send` and `read` reject with the codes below when the stream breaks off. It doesn't come back by itself: open another
  and say where to go on.

### Errors

Every failure is an `Error` with a `code`. Branch on the code; the message is English, for logs, and may change. That of
`ERR_LINK_START` is a sentence for the person, with the path in it.

| `code`                                       | From                                                | When                                                                                                                                                                            |
| -------------------------------------------- | --------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `ERR_LINK_START`                             | `start`                                             | The client can't start: a [`StartError`](host.md#starterror), a relay that is no address, or an NSH app with no data folder. After it `start` can be called again               |
| `ERR_LINK_NOT_STARTED`                       | all but `start`, `stop`, `hosts`, `hostOf`          | `start` hasn't resolved yet, or `stop` was called                                                                                                                               |
| `ERR_LINK_INVALID_LINK`                      | `hostOf`, `pair`                                    | The text is no pairing link, or comes from a newer version                                                                                                                      |
| `ERR_LINK_INVALID_CODE`                      | `find`                                              | The text isn't twelve digits                                                                                                                                                    |
| `ERR_LINK_NO_DISCOVERY`                      | `find`, `inviteTo`                                  | `start` was given no `discovery`; for `inviteTo`, the host's                                                                                                                    |
| `ERR_LINK_DISCOVERY_UNREACHABLE`             | `find`                                              | The discovery service didn't answer within 10 seconds, or not as one does                                                                                                       |
| `ERR_LINK_CODE_NOT_FOUND`                    | `find`                                              | No host shows a code that begins like this one, or this device's clock is off by an hour or more                                                                                |
| `ERR_LINK_WRONG_CODE`                        | `find`                                              | A host shows a code that begins like this one and ends differently                                                                                                              |
| `ERR_LINK_CODE_VOID`                         | `find`, `join`                                      | Wrong codes were tried three times, by whomever                                                                                                                                 |
| `ERR_LINK_USED`                              | `pair`, `find`, `join`                              | Another device has paired with this link or code, or this one has and was revoked since                                                                                         |
| `ERR_LINK_EXPIRED`                           | `pair`, `find`, `join`                              | The link or the code wasn't used in time, or a code was cancelled                                                                                                               |
| `ERR_LINK_UNKNOWN_INVITATION`                | `pair`                                              | The host doesn't know this invitation: it was cancelled, or the host has restarted since                                                                                        |
| `ERR_LINK_HOST_FAILED`                       | `pair`, `join`, `inviteTo`, `renameOn`, `revokeOn`  | The host couldn't save the change. A link or a code still works                                                                                                                 |
| `ERR_LINK_NOT_UNDERSTOOD`                    | `pair`, `find`, `join`                              | The host's answer makes no sense to this version                                                                                                                                |
| `ERR_LINK_UNREACHABLE`                       | `pair`, `find`, `join`, `fetch`, `open`             | The host didn't answer in time: 30 seconds to pair or to find it, 20 to connect for a request or a stream. A request wasn't sent. Also when the host doesn't speak the protocol |
| `ERR_LINK_UNKNOWN_HOST`                      | `fetch`, `open`, `forget`                           | No joined host has this identity                                                                                                                                                |
| `ERR_LINK_NOT_PAIRED`                        | `fetch`, its body, and a stream's `send` and `read` | The host doesn't trust this device any more. It has to pair again                                                                                                               |
| `ERR_LINK_INTERRUPTED`                       | `fetch`, its body, and a stream's `send` and `read` | The connection ended before the whole answer arrived, or the host gave the stream up. The host may have acted on what was sent                                                  |
| `ERR_LINK_ENDED`                             | a stream's `send`, `join`                           | The app has called `finish` or `close` on the stream, or `leave` on the found host                                                                                              |
| `ERR_LINK_NOT_ALLOWED`                       | `devicesOf`, `inviteTo`, `renameOn`, `revokeOn`     | The host doesn't let this device manage it                                                                                                                                      |
| `ERR_LINK_UNKNOWN_DEVICE`                    | `renameOn`, `revokeOn`                              | No device of the host has this identity                                                                                                                                         |
| `ERR_LINK_INVALID_NAME`                      | `renameOn`                                          | The name is empty, longer than 64 characters, or has a control character                                                                                                        |
| `ERR_LINK_NO_RELAY`, `ERR_LINK_NO_FREE_CODE` | `inviteTo`                                          | A code was asked for, and the host has none to give, as [there](link-host.md#errors)                                                                                            |
| `ERR_LINK_NOT_SAVED`                         | `pair`, `join`, `forget`                            | The list of joined hosts couldn't be written. After `pair` and `join` the host does trust this device: call it again                                                            |
| `ERR_LINK_FAILED`                            | any                                                 | Anything a later version adds before it has a code of its own                                                                                                                   |

## What the app has to do

The package shows nothing, so these are the app's:

- **Ask before joining.** Anyone can make a link that leads to their own host, and any site can open the app with it. Show
  a question before `Link.pair` and before a found host's `join`, one at a time, with the declining answer as the one the
  return key gives. After `Link.find` the question has the host's name.
- **Say what went wrong** by the `code` of the error, in the person's language. The `message` is for a log.
- **Show whether a host can be reached**, from its `presence`, and that one that is `notPaired` needs a new link.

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

Join with a short code the person typed, once they have seen whose it is:

```tsx
import { AlertDialog } from "nsh/base";
import { Link } from "xshell-link";

await Link.start({ name: "Aning's phone", discovery: "https://dns.example.com" });

export async function joinByCode(code: string) {
  const found = await Link.find(code);
  const { action } = await AlertDialog.show({
    title: `Join ${found.name}?`,
    actions: [
      { id: "cancel", label: "Not now", role: "cancel" },
      { id: "join", label: "Join" },
    ],
  });
  if (action === "join") await found.join();
  else found.leave();
}
```

Read an answer as it is being written, and let the person stop it. `cleanup` ends it with the component:

```tsx
import { cleanup, signal, Text } from "nsh";
import { Link } from "xshell-link";

export function Answer(props: { host: string; question: string }) {
  const text = signal("");
  const stopping = new AbortController();
  const ask = async () => {
    const answer = await Link.fetch(props.host, "/questions", {
      method: "POST",
      body: props.question,
      signal: stopping.signal,
    });
    const decoder = new TextDecoder();
    for await (const bytes of answer.body ?? []) text.set(text() + decoder.decode(bytes, { stream: true }));
  };
  ask().catch((error) => stopping.signal.aborted || text.set(String(error)));
  cleanup(() => stopping.abort());
  return <Text class="text-foreground">{text()}</Text>;
}
```

Send a request:

```tsx
import { Link } from "xshell-link";

export async function addTask(host: string, title: string) {
  const answer = await Link.fetch(host, "/tasks", {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({ title }),
  });
  if (!answer.ok) throw new Error(`The computer said ${answer.status}`);
  return await answer.json();
}
```

## Where it keeps its files

In the folder `link` in the NSH app's data folder (`process.dataDir`): the key, and [`hosts.json`](client.md#hostsjson).
Each NSH app has its own. Where a system keeps keys in a store of its own, link doesn't use it yet, so whoever can read
the app's data can read the key.

## Permissions

NSH's `capabilities.network` doesn't cover link, which opens its own sockets. The package brings what the systems ask
for: the sentence iOS and macOS show before an app may talk to devices on the same network
(`NSLocalNetworkUsageDescription`). The same yes lets the app [find a host on the local network](local-network.md); it
needs neither Apple's multicast entitlement nor a Bonjour entry. An app words it for itself by setting the key in its
own `nsh.json`.

## Testing an app that uses it

`nsh test` runs an app with no data folder, so `Link.start` fails there. Give it a stand-in with `open`'s `modules`, and
`Link.pair` and `Link.find` too, under the module's name `xshell-link/native`, as the [sample client's test](../../examples/client/App.test.tsx) does.
What `Link.find` gives then has a name, but neither `join` nor `leave`, since a stand-in gives values alone.
`Link.hosts()` and `Link.fetch` can't have one: a stand-in can return neither an accessor nor a `Response`. The hosts stay
an empty list. How an app does with a
real host is tested with NSH's own driver, as in [`tests/sample_client.rs`](../../tests/sample_client.rs).
