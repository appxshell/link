# Connection UI, in TSX

Components of `xshell-link/ui`, for [NSH](https://nsh.dev) apps: joining a host, the joined hosts, and whether each can
be reached.

## Usage

For an app on a person's other device that embeds link and wants pairing and its hosts on screen without writing them.
The components call [`Link`](link.md) themselves, speak English and simplified and traditional Chinese, and look as
[ui.xshell](https://github.com/appxshell/ui)'s own do, whose theme the app brings.

Search terms: pairing screen, join a computer, paste a link, type a code, scan a QR code, open the app from a link, list
of computers, forget a computer, online badge.

## When not to use

| Need                                                        | Use instead                                                                                                                  |
| ----------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------- |
| The host's side: a QR code, the link, the devices it trusts | [Host, in Rust](host.md), and a screen or terminal of the app's own, as the [sample host](../../examples/host/README.md) has |
| Another look, another language, or no ui.xshell in the app  | [Link, in TSX](link.md), which gives all that these components show                                                          |

## Set up

```sh
nsh add github:appxshell/link
nsh add github:appxshell/ui
```

- **The app names ui.xshell in its own `nsh.json`**, at the version it wants: that one is used for link's components
  too. An app that leaves it out gets the version that link was tested with.
- **The app brings a theme with ui.xshell's names** in `nsh.json`'s `"theme"`: a copy of ui.xshell's
  `theme/app-theme.json`, with the app's own colors in it.
- `applyPreferences()` of `xshell-ui` runs once, before `mount`.
- `Link.start` has resolved before a person can join. How it failed is the app's to show.

An app that doesn't import `xshell-link/ui` needs none of these.

## API

### `<PairDevice>`

A field for the pairing link with a button, and the question before joining: a dialog that then waits for the host and
says what went wrong. Its first button, which has the focus, declines. With `code` the field takes a [short
code](link.md#functions) too; the device then finds the host first, and the question has its name.

| Prop       | Type                         | Default | Description                                                                                                                         |
| ---------- | ---------------------------- | ------- | ----------------------------------------------------------------------------------------------------------------------------------- |
| `scan`     | `boolean`                    | `false` | Whether the text under the field offers scanning too, on a phone. Only for an app that opens for its links and has `<PairingLinks>` |
| `code`     | `boolean`                    | `false` | Whether the field takes a short code too. Only for an app that gives `Link.start` a `discovery`                                     |
| `onJoined` | `(host: JoinedHost) => void` |         | Runs once this device has joined a host with a link or a code from this field                                                       |
| `class`    | `string`                     |         | NSH classes for its place in the app                                                                                                |
| `testID`   | `string`                     |         | For tests                                                                                                                           |

### `<PairingLinks>`

Takes the pairing links that open the app, asks the same question, and shows nothing until one comes. An app has
**one**, in a place that is always on screen. Links of the app's that aren't pairing links are left alone. The app
claims its pairing page in `nsh.json`'s [`"links"`](../../examples/client/README.md#links-that-open-the-app).

| Prop       | Type                         | Description                                                             |
| ---------- | ---------------------------- | ----------------------------------------------------------------------- |
| `onJoined` | `(host: JoinedHost) => void` | Runs once this device has joined a host with a link that opened the app |

Only one question is shown at a time, whichever component asks. A link that comes meanwhile waits for its turn.

### `<HostList>`

The joined hosts, each with its presence in words and a button that forgets it once the person agrees. With no hosts it
says so.

| Prop          | Type                         | Description                                                                                                                 |
| ------------- | ---------------------------- | --------------------------------------------------------------------------------------------------------------------------- |
| `hosts`       | `JoinedHost[]`               | Required. What the accessor of `Link.hosts()` gives, or the part of it to show                                              |
| `onSelect`    | `(host: JoinedHost) => void` | Required. Runs when the person picks a host                                                                                 |
| `selected`    | `string`                     | The `id` of the host that the app shows now                                                                                 |
| `onForgotten` | `(host: JoinedHost) => void` | Runs once the person has forgotten a host: the app drops what it keeps for it                                               |
| `app`         | `string`                     | The app's name, shown before each host's as "App · Home computer", for a person with several apps on hosts of the same name |
| `class`       | `string`                     | NSH classes for its place in the app                                                                                        |
| `testID`      | `string`                     | For tests                                                                                                                   |

### `<LinkStatus>`

A badge with a host's presence: connecting, online with its path and round trip, offline, or that the host has removed
this device.

| Prop       | Type                                   | Description                          |
| ---------- | -------------------------------------- | ------------------------------------ |
| `presence` | [`HostPresence`](link.md#hostpresence) | Required. A joined host's `presence` |
| `class`    | `string`                               | NSH classes for its place in the app |
| `testID`   | `string`                               | For tests                            |

## Example

```tsx
import { mount, View } from "nsh";
import { Link } from "xshell-link";
import { HostList, PairDevice, PairingLinks } from "xshell-link/ui";
import { applyPreferences } from "xshell-ui";

applyPreferences();
const hosts = await Link.hosts();
await Link.start({ name: "Aning's phone" });

mount(() => (
  <View class="bg-layer-base-bg flex-1 gap-6 p-6">
    <PairingLinks />
    <PairDevice scan />
    <HostList hosts={hosts()} onSelect={(host) => console.log(host.id)} />
  </View>
));
```

The [sample client](../../examples/client/README.md) is a whole app around them.

## Testing an app that uses it

As for [an app that uses `Link`](link.md#testing-an-app-that-uses-it). The questions are ui.xshell's dialogs, not the
system's: a test finds them by `id:join-question` and `id:forget-question` and presses their buttons. What went wrong is in
`id:join-question-error` and `id:forget-question-error`.
