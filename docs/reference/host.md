# Host, in Rust

`xshell_link_sdk::Host`.

## Usage

For the always-on program that a person's devices connect to. It invites devices to pair, keeps the roster of those it
trusts, and answers requests only when they come from one of them.

Search terms: server, daemon, headless, HTTP, axum, serve, pair, QR code, accept connections, trusted devices, device list, unpair, forget
a device.

## When not to use

| Need                                                  | Use instead                                                                                            |
| ----------------------------------------------------- | ------------------------------------------------------------------------------------------------------ |
| Join a host and connect to it from another device     | [Client](client.md)                                                                                    |
| Store permissions, push tokens or settings by device  | The app's own storage, keyed by `Device::id`                                                           |
| Look at a running host's devices from another process | Ask the running program: a state folder has one host at a time, and its files are never edited by hand |

## API

### Functions

| Name                               | Type                            | Description                                                                                                                                                                                                                                                                                 |
| ---------------------------------- | ------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `Host::start(config)`              | `Result<Host, StartError>`      | Starts the host that lives in the state folder, or a new one there. Makes the folder when it is missing, and the key when the key store has none. The folder is held until the `Host` has stopped and is dropped                                                                            |
| `Host::id()`                       | `EndpointId`                    | This host's identity                                                                                                                                                                                                                                                                        |
| `Host::invite(lifetime)`           | `Invitation`                    | Offers to pair one device within `lifetime`, at most an hour. Five minutes is plenty for one person with both devices at hand. Waits up to 10 seconds for a relay, so that the link works from elsewhere                                                                                    |
| `Host::invite_with_code(lifetime)` | `Result<Invitation, CodeError>` | The same, with a [short code](short-code.md) to type besides the link, for a device where the link can be neither scanned nor pasted. Lasts 10 minutes at most, link and all. Call it only when a person asks for a code: each opens a second way in, at which anyone can guess three times |
| `Host::accept()`                   | `Option<DeviceConnection>`      | The next connection from a device on the roster; `None` once the host has stopped. A program with ALPNs of its own calls it in a loop, from one task or several                                                                                                                             |
| `Host::serve(service)`             | `()`                            | Answers the devices' [requests](#requests) with any `tower` service of HTTP, such as an axum `Router`, from now on. A second call replaces the first. Until it is called, a request gets status 503                                                                                         |
| `Host::devices()`                  | `Vec<Device>`                   | The devices this host trusts, the one that paired first at the front                                                                                                                                                                                                                        |
| `Host::presence(id)`               | `Option<DevicePresence>`        | Whether a device is there now. `None` when it isn't on the roster                                                                                                                                                                                                                           |
| `Host::changes()`                  | `Changes`                       | Tells when `devices` or the presence of one has changed: `while changes.next().await { … }`. Several changes may count as one. `next` returns `false` once the host is dropped                                                                                                              |
| `Host::rename(id, name)`           | `Result<(), ChangeError>`       | Changes a device's name. Drops the spaces around it; 1 to 64 characters are left, none a control character                                                                                                                                                                                  |
| `Host::revoke(id)`                 | `Result<Device, ChangeError>`   | Takes a device off the roster and closes its connections. Returns what the roster knew of it, so the app can delete what it kept for the device. To come back, the device has to pair again                                                                                                 |
| `Host::stop()`                     | `()`                            | Closes every connection and waits until the devices have been told, or a few seconds have passed. They then show the host offline at once. Dropping a `Host` instead leaves them to notice by silence                                                                                       |

All but `id`, `serve`, `devices`, `presence` and `changes` are `async` and need a Tokio runtime. All take `&self`, so an `Arc<Host>` serves several
tasks. `rename` and `revoke` have saved the change when they return, and finish it even when their future is dropped; on
an error nothing has changed.

### Requests

A device sends them with [`Client::fetch`](client.md#functions) or [`Link.fetch`](link.md#functions). They are HTTP/1.1, and
link's own; the host opens no port for them.

- **Who asks** is a [`Device`](#device) among the request's extensions: `Extension<Device>` in an axum handler. It is on
  the roster at that moment. What it may do is the app's to say. No header tells it, since a device could write one.
- **The request's body** is a [`Body`](client.md#body). link sets no limit on it; axum's own extractors take 2 MB unless told
  otherwise.
- **An answer can go on** for as long as its body does, which is how a host keeps telling a device something. Other
  requests are answered meanwhile. A device has at most 100 requests open at a time; more wait.
- **When the device gives the request up**, goes away or is revoked, the handler's future or the answer's body is dropped.
- A service that returns an error gives the device status 500, and the error goes to the log.

### `HostConfig`

Every field is given: link picks no folder, no relay and no name for a program.

| Field              | Type             | Description                                                                                                                                                                                                                                                                                                                   |
| ------------------ | ---------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `state_folder`     | `PathBuf`        | [The state folder](#the-state-folder)                                                                                                                                                                                                                                                                                         |
| `key_store`        | `KeyStore`       | Where the secret key is kept                                                                                                                                                                                                                                                                                                  |
| `name`             | `String`         | What devices show this host as, such as "Home computer". The rules of a device's name                                                                                                                                                                                                                                         |
| `relays`           | `RelayMode`      | iroh's type. `RelayMode::custom([url])` for relays of your own. `RelayMode::Disabled` for none, and then only devices that can reach the host directly connect. `RelayMode::Default` is iroh's public relays, which are for development                                                                                       |
| `next_relays`      | `Vec<RelayUrl>`  | Relays that `relays` will name later. Devices remember them; the host isn't reached through them yet. See [Moving to another relay](#moving-to-another-relay). Empty at all other times                                                                                                                                       |
| `announce_locally` | `bool`           | Whether the host says [on its local networks](local-network.md) where it is, so that a paired device there finds it at a new address and with no relay. `true` for a computer at home or in an office. The name it says stays the same on every network, so a host that travels may want `false`                              |
| `discovery`        | `Option<String>` | The web address of the [discovery service](short-code.md#the-place), such as `https://dns.example.com`, by which a device finds this host with a short code. The device needs the same one. `None` when there is none, and then `invite_with_code` fails. The service sees this computer's IP address whenever a code is made |
| `pairing_page`     | `Option<String>` | The page of the app's own site that [pairing links](pairing.md#the-link) lead to: `https`, with no `#`. `None` when the app has no site, and then an invitation is the ticket alone                                                                                                                                           |
| `management`       | `Management`     | [Which paired devices may manage this host](#management) from where they are                                                                                                                                                                                                                                                  |
| `alpns`            | `Vec<Vec<u8>>`   | The app's own protocols, such as `b"xshell/<app>/1"`, the preferred first, for `accept`. None may start with `xshell/link/`. Empty when requests are all the app needs                                                                                                                                                        |

### `KeyStore`

| Variant         | Where the key is                                                                                                                          |
| --------------- | ----------------------------------------------------------------------------------------------------------------------------------------- |
| `File`          | `identity.key` in the state folder, made on first start                                                                                   |
| `Supplied(key)` | With the embedding program, which brings the same `SecretKey` on every start. link writes it nowhere, and doesn't look for `identity.key` |

### `DevicePresence`

| Variant                       | Meaning                                                                                                                                                              |
| ----------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `Online { path, round_trip }` | The device's program is running and connected, by `Path::Direct` or `Path::Relayed`. `round_trip` is a message there and back                                        |
| `Offline`                     | It isn't. A device that says goodbye is offline at once, one that vanishes [within 15 seconds](control.md#timing), and a phone's app soon after it leaves the screen |

It decides nothing: a device that shows offline may be connecting right now.

What a program keeps for a device it deletes once the device is no longer in `devices()`: compare at the start, since a
device may have been revoked before the program last stopped, and on each change.

### `Management`

Paired devices can list the host's devices, invite others, rename and revoke, with [the client's
calls](client.md#managing-a-host). link answers them, and the program only says who may:

| Variant     | Who                                                                                                                                                                                       |
| ----------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `Everyone`  | Every paired device; the default. A lost phone can then be revoked from any other device, and whoever holds an unlocked one can manage too                                                |
| `Nobody`    | Only the program itself                                                                                                                                                                   |
| `Ask(rule)` | Those that `rule` lets: an `Arc` of a function that gets the `Device` and the `ManagementRequest` (`List`, `Invite`, `Rename(id)` or `Revoke(id)`) before each request. It shouldn't wait |

What a device changes shows in `devices` and is told by `changes`, like every other change.

### `Invitation`

| Name            | Type             | Description                                                                                                                                                                                                                      |
| --------------- | ---------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `link()`        | `&str`           | [The pairing link](pairing.md#the-link), or the ticket alone without a pairing page. Show it as a QR code and as text to copy. Whoever sees it first can use it, so keep it out of logs                                          |
| `expires()`     | `SystemTime`     | When it stops working                                                                                                                                                                                                            |
| `local_only()`  | `bool`           | Whether the host was on no relay when it made the link, because it has none or reached none in time. The link then works only for a device that can reach the host directly, usually on the same network. Say so beside the link |
| `code()`        | `Option<&str>`   | The short code, as `4821 5932 0718`, when it was made with one. It and the link are one invitation: whichever is used first uses it up                                                                                           |
| `code_voided()` | `bool`           | Waits until the code stops working. `true` when three wrong ones were tried: say so, and that the link still works. `false` when the whole invitation has ended, and at once when it has no code                                 |
| `paired()`      | `Option<Device>` | Waits until a device has paired with it, and gives that device; `None` when it expired or was cancelled                                                                                                                          |
| `cancel()`      | `()`             | Ends it now. A device whose pairing has already begun still gets in                                                                                                                                                              |

Dropping an `Invitation` changes nothing: the link and the code stay good until it is used or expires. It doesn't
outlast the `Host`. Several can be open at once.

### `DeviceConnection`

| Field        | Type         | Description                                                                                                                                                                                                                              |
| ------------ | ------------ | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `device`     | `Device`     | The device at the other end, as the roster had it when it connected                                                                                                                                                                      |
| `connection` | `Connection` | iroh's, to accept and open streams on. Its `alpn()` says which of the app's protocols. Dropping the last clone closes it. A device's requests and streams on one protocol share one connection, so go on accepting streams until it ends |

### `Device`

| Field         | Type                 | Description                                                                                                                                                                         |
| ------------- | -------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `id`          | `EndpointId`         | The device's identity                                                                                                                                                               |
| `name`        | `String`             | Shown to people. The device chose it when it paired                                                                                                                                 |
| `platform`    | `Platform`           | `Android`, `Ios`, `Linux`, `Macos`, `Windows`, or `Unknown` for a newer one                                                                                                         |
| `joined`      | `SystemTime`         | When it paired, to the second                                                                                                                                                       |
| `last_online` | `Option<SystemTime>` | When a connection of its last began or ended, to the second; `None` when it hasn't connected since it paired. A [client](client.md) connects when it starts and stays until it ends |

### `StartError`

What a host or a [client](client.md) returns when it can't start. Its message is a sentence for the person who runs the
program, with the path in it. Print it with `{error}`: an error returned from `main` prints as Rust's debug text
instead. The files in the folder are left as they are.

| Variant              | When                                                                                                                    |
| -------------------- | ----------------------------------------------------------------------------------------------------------------------- |
| `FolderShared`       | Other users have access to the state folder. "The state folder can be opened by other users. Set its mode to 700: …"    |
| `FileShared`         | Other users have access to a file in it. "The file can be opened by other users. Set its mode to 600: …"                |
| `KeyDamaged`         | The key file holds no key. It is never replaced: a new key is a new identity, and every pairing would have to be redone |
| `FileDamaged`        | The roster file isn't a roster, or the joined hosts file no list of hosts                                               |
| `FileNewer`          | A newer link wrote that file in a format this one doesn't know                                                          |
| `InUse`              | Another host or client is running on this state folder                                                                  |
| `Io`                 | The system refused to read or write                                                                                     |
| `InvalidName`        | `name` is empty, over 64 characters, or has a control character                                                         |
| `InvalidPairingPage` | `pairing_page` isn't an `https` address, or has a `#`                                                                   |
| `InvalidDiscovery`   | `discovery` isn't an `https` or `http` address, or has a `?` or a `#`                                                   |
| `ReservedAlpn`       | One of `alpns` starts with `xshell/link/`                                                                               |
| `Network`            | The system gave no UDP socket                                                                                           |

### `CodeError`

Why there is no short code. `invite` works all the same.

| Variant                | When                                                                                                   |
| ---------------------- | ------------------------------------------------------------------------------------------------------ |
| `NoDiscovery`          | The host was started without `discovery`                                                               |
| `NoRelay`              | The host has no relay, or reached none within 10 seconds. A device finds it by a code only through one |
| `DiscoveryUnreachable` | The discovery service didn't answer, or not as one does                                                |
| `NoFreePlace`          | Every place that was tried is taken. All are free again at the next full hour                          |
| `Network`              | The system gave no endpoint                                                                            |

### `ChangeError`

| Variant         | When                                                              |
| --------------- | ----------------------------------------------------------------- |
| `UnknownDevice` | No device on the roster has this identity                         |
| `InvalidName`   | The name is empty, over 64 characters, or has a control character |
| `NotSaved`      | The roster file couldn't be written                               |

`KeyStore`, `Platform`, `StartError`, `CodeError` and `ChangeError` can gain variants, and `Device` and
`DeviceConnection` fields, in a compatible release.

## Who gets in

- **A device on the roster**, on the app's ALPNs. Its connection comes out of `accept`. It also gets through on link's
  [control protocol](control.md), by which it sees that the host is online; the app doesn't hear of that one.
- **A device with an open invitation**, on link's pairing ALPN, and only onto the roster. It connects again for the
  rest. One that has the invitation's short code comes to an identity made for that code, on a relay and nowhere else,
  and gets no further than the roster either.
- **Nobody else.** A connection from any other identity is closed with the code `xshell_link_sdk::NOT_PAIRED` before the app
  hears of it. A revoked device's connections close with the same code, so a device that sees it knows to pair again.

The codes from `0x6c696e00` to `0x6c696eff` are link's; an app that closes a connection picks another.

## Examples

Start a host, pair one device, and answer what devices send:

```rust
use std::time::Duration;

use axum::{Extension, Router, routing::post};
use xshell_link_sdk::{Device, Host, HostConfig, KeyStore, Management, iroh::RelayMode};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let config = HostConfig {
        state_folder: "/var/lib/my-app/link".into(),
        key_store: KeyStore::File,
        name: "Home computer".to_owned(),
        relays: RelayMode::custom(["https://relay.example.com".parse()?]),
        next_relays: Vec::new(),
        announce_locally: true,
        discovery: None,
        pairing_page: Some("https://my-app.example.com/pair".to_owned()),
        management: Management::Everyone,
        alpns: Vec::new(),
    };
    let host = Host::start(config).await.unwrap_or_else(|error| {
        eprintln!("{error}");
        std::process::exit(1);
    });
    host.serve(Router::new().route("/messages", post(answer)));

    let invitation = host.invite(Duration::from_secs(5 * 60)).await;
    println!("Open this on your other device: {}", invitation.link());
    match invitation.paired().await {
        Some(device) => println!("{} has joined", device.name),
        None => println!("Nobody joined in time"),
    }

    tokio::signal::ctrl_c().await?;
    host.stop().await;
    Ok(())
}

async fn answer(Extension(device): Extension<Device>, message: String) -> &'static str {
    println!("{}: {message:?}", device.name);
    "got it"
}
```

Take connections on a protocol of the app's own, one of `alpns`:

```rust
use xshell_link_sdk::{DeviceConnection, Host};

async fn take(host: &Host) {
    while let Some(arrival) = host.accept().await {
        tokio::spawn(echo(arrival));
    }
}

async fn echo(DeviceConnection { device, connection, .. }: DeviceConnection) {
    while let Ok((mut send, mut receive)) = connection.accept_bi().await {
        let Ok(message) = receive.read_to_end(64 * 1024).await else {
            continue;
        };
        println!("{} sent {} bytes", device.name, message.len());
        if send.write_all(&message).await.is_ok() {
            let _ = send.finish();
        }
    }
}
```

Show a short code when a person asks for one. The host needs `discovery` and a relay:

```rust
use std::time::Duration;

use xshell_link_sdk::Host;

async fn show_code(host: &Host) {
    let invitation = match host.invite_with_code(Duration::from_secs(5 * 60)).await {
        Ok(invitation) => invitation,
        Err(error) => return println!("There is no short code: {error}"),
    };
    println!("Type this on your other device: {}", invitation.code().unwrap_or_default());
    if invitation.code_voided().await {
        println!("Wrong codes were tried too often. Make a new one");
    }
}
```

Bring the key from a systemd credential or a Docker secret. The text is what `identity.key` holds, 64 hexadecimal
digits:

```rust
use xshell_link_sdk::{KeyStore, iroh::SecretKey};

fn key_store() -> Result<KeyStore, Box<dyn std::error::Error>> {
    let key: SecretKey = std::fs::read_to_string("/run/secrets/link-key")?.trim_end().parse()?;
    Ok(KeyStore::Supplied(key))
}
```

## Where devices find it

A host tells every device that connects where it is found: all its relays and its own addresses, and again when one of
them changes. The device remembers it for the next time. So a paired device finds the host again

- **at any relay it knows of**, wherever both are. A host with several relays may use another one after each start;
- **at its address on the same network**, without a relay too. A host has two UDP ports of its own, picked by its
  identity: one between 49152 and 65535, and one between 16384 and 32767 for when it can't have the first. Another
  program may have it, or Windows may keep it back for itself. A device tries both. Only a host that can have neither
  takes any other;
- **anywhere on the same network**, when the host is [announced](#hostconfig) there. Its address may have changed. Its
  port may be neither of its own only for devices on Windows and Linux; phones and Macs then need the relay, or one of
  the two to be free again at the host's next start. The network has to let [multicast](local-network.md#limits)
  through, and most at home do.

A device that finds it in none of these ways has to pair again: one elsewhere that hasn't connected since before the
host moved.

### Moving to another relay

1. Start the host with `next_relays` naming the new relay, and `relays` as before.
2. Wait until every device has connected once. `Device::last_online` tells.
3. Start the host with the new relay in `relays`, and `next_relays` empty. The old relay can go.

A device that was missed still finds the host on the same network, and learns the new relay there.

## The state folder

The embedding program picks it, and link never does. It belongs on storage that outlives the program: in Docker, a
folder inside a volume rather than the volume's own root, which Docker opens to others.

| File           | What it holds                                                             |
| -------------- | ------------------------------------------------------------------------- |
| `identity.key` | The secret key, as 64 hexadecimal digits and a line end. Only with `File` |
| `roster.json`  | The roster, below. Made when the first device pairs                       |
| `in-use.lock`  | Nothing. The running host holds a lock on it                              |

- **Closed to other users.** Whoever reads the key can pose as the host, and whoever writes the roster can add a device
  the host trusts. link makes the folder with mode 700 and the files with 600, and doesn't start when any of them is
  open to more. Windows has no such modes and link checks nothing there, so pick a folder in the user's profile.
- **Never half written.** A change is written to a new file that then takes the old one's place.
- **One role each.** A program that is both host and client gives each its own folder, and they are two devices.
- **Losing `identity.key` is losing the host.** The next start makes a new identity, and every device has to pair again.

### `roster.json`

```json
{
  "version": 1,
  "devices": [
    {
      "id": "3b6a27bcceb6a42d62a3a8d02a6f0d73653215771de243a63ac048a18b59da29",
      "name": "Aning's phone",
      "platform": "ios",
      "joined": 1798000000,
      "last_online": 1798003600
    }
  ]
}
```

Times are whole seconds since 1970; `last_online` can be `null`. `platform` is a `Platform` in lower case, and one that
link doesn't know reads as `Unknown`. A change that an older link would misread raises `version`, and an older link then
refuses the file with `FileNewer`.
