# Client, in Rust

`xshell_link_sdk::Client`.

## Usage

For the app on a person's other device: a phone, a laptop. It joins hosts with a pairing link or a short code, remembers
them, connects to them, and knows at any time which can be reached and by which path.

Search terms: join, pair, scan, paste a link, type a code, PIN, connect, dial, remote, known hosts, forget a host,
stream, streaming answer, online, offline, presence, status, latency, direct, relayed.

## When not to use

| Need                                     | Use instead                                                                         |
| ---------------------------------------- | ----------------------------------------------------------------------------------- |
| Accept devices and decide who is trusted | [Host](host.md)                                                                     |
| Remove this device from a host's roster  | `Host::revoke` on the host. `Client::forget` only makes this device forget the host |

## API

### Functions

| Name                         | Type                                            | Description                                                                                                                                                                                                                                                                                                       |
| ---------------------------- | ----------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `Client::start(config)`      | `Result<Client, StartError>`                    | Starts the client that lives in the state folder, or a new one there, as [`Host::start`](host.md#functions) does. The folder is held until the `Client` has stopped and is dropped                                                                                                                                |
| `Client::id()`               | `EndpointId`                                    | This device's identity                                                                                                                                                                                                                                                                                            |
| `Client::pair(link)`         | `Result<JoinedHost, PairError>`                 | Joins the host that made the link. Ask the person before calling it: anyone can make a link that leads to their own host. Calling it again with the same link is safe when the first answer was lost                                                                                                              |
| `Client::find(code)`         | `Result<FoundHost, FindError>`                  | Finds the host that shows a short code, and has both sides prove the code to each other. Nothing is joined yet: show the person the host's name first. A wrong code uses up one of the three tries that the host's code has                                                                                       |
| `Client::hosts()`            | `Vec<JoinedHost>`                               | The hosts this device has joined, the first joined at the front                                                                                                                                                                                                                                                   |
| `Client::presence(id)`       | `Option<Presence>`                              | Whether a joined host can be reached now. `None` when this device hasn't joined it                                                                                                                                                                                                                                |
| `Client::changes()`          | `Changes`                                       | Tells when `hosts` or the presence of one has changed: `while changes.next().await { … }`. Several changes may count as one. `next` returns `false` once the client is dropped                                                                                                                                    |
| `Client::fetch(id, request)` | `Result<http::Response<Body>, StreamError>`     | An HTTP request to a joined host, for the service it [serves](host.md#requests). Takes an `http::Request` whose body is a `String` or any other `http_body::Body`; of its address, only the path and the query count. Returns once the answer's head is there, and waits for that as long as the connection lasts |
| `Client::open(id, alpn)`     | `Result<(SendStream, RecvStream), StreamError>` | A stream to a joined host for as long as both sides want it: bytes there and bytes back. The streams are iroh's. The host hears of it with the first bytes that are sent, so the device speaks first                                                                                                              |
| `Client::connect(id, alpn)`  | `Result<Connection, ConnectError>`              | A connection of the caller's own to a joined host, directly or through a relay, for what `fetch` and `open` don't do: streams that the host opens, one-way streams, datagrams. The connection is iroh's                                                                                                           |
| `Client::forget(id)`         | `Result<JoinedHost, ForgetError>`               | Takes a host off the list. Open connections and streams stay, and the host keeps this device on its roster until someone revokes it there                                                                                                                                                                         |
| `Client::stop()`             | `()`                                            | Closes every connection and waits until the hosts have been told, or a few seconds have passed                                                                                                                                                                                                                    |

All but `id`, `hosts`, `presence` and `changes` are `async` and need a Tokio runtime. All take `&self`.

From `start` to `stop` a client stays in touch with every host it has joined, over [a connection of link's
own](control.md), and looks for those it has lost, at the addresses it knows and [on the local
network](local-network.md). The app does nothing for it.

**Requests and streams to one host on one protocol share a connection.** The client makes it for the first of them and
keeps it, so that the next ones start at once. When it has ended, or the host was offline in between, the next one gets
a new connection. A slow reader holds up only its own stream.

**A host that doesn't trust this device** closes the connection with the code `xshell_link_sdk::NOT_PAIRED`. That can come
just after `connect` or `open` returned, so look for it where a stream fails. `StreamError::from` turns iroh's errors on
a stream or a connection into link's:

```rust
use xshell_link_sdk::{StreamError, iroh::endpoint::ReadError};

fn has_to_pair_again(error: ReadError) -> bool {
    matches!(StreamError::from(error), StreamError::NotPaired)
}
```

### Managing a host

A paired device can manage its host, when the host [lets it](host.md#management):

| Name                                           | Type                                   | Description                                                                                                                                              |
| ---------------------------------------------- | -------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `Client::devices_of(host)`                     | `Result<Vec<HostDevice>, ManageError>` | The devices the host trusts, the one that paired first at the front, as they are now. Nothing tells of a change: ask again                               |
| `Client::invite_to(host, lifetime, with_code)` | `Result<Invitation, ManageError>`      | Has the host offer to pair one more device, as its own [`invite`](host.md#functions) does; `with_code` for a short code too                              |
| `Client::rename_on(host, device, name)`        | `Result<(), ManageError>`              | Changes the name the host shows a device by                                                                                                              |
| `Client::revoke_on(host, device)`              | `Result<Device, ManageError>`          | Takes a device off the host's roster and has its connections closed at once. The device may be this one, by `Client::id()`; the host is then `NotPaired` |

A `HostDevice` has the `device`, a [`Device`](host.md#device), and its `presence`, a
[`DevicePresence`](host.md#devicepresence).

The [`Invitation`](host.md#invitation) is the same as a host's own. The host holds it, so it stays good when this device
goes offline. `paired` and `code_voided` then end as if it had ended unused: `devices_of` tells who has joined.

### `ManageError`

| Variant                 | When                                                                                                                         |
| ----------------------- | ---------------------------------------------------------------------------------------------------------------------------- |
| `NoAnswer(StreamError)` | The host gave no answer. After `Interrupted` it may have done it all the same. A host too old to be managed is `Unreachable` |
| `NotAllowed`            | The host doesn't let this device do that                                                                                     |
| `UnknownDevice`         | No device on the host's roster has this identity                                                                             |
| `InvalidName`           | The name is empty, longer than 64 characters, or has a control character                                                     |
| `NoCode(CodeError)`     | The host has [no short code to give](host.md#codeerror). Without one the invitation works                                    |
| `HostFailed`            | The host couldn't do it, and its log says why                                                                                |
| `NotUnderstood`         | The two have versions of link that don't understand each other in this                                                       |

### `Body`

What an answer carries, and on [the host](host.md#requests) what a request does. It is an `http_body::Body`, so whatever
takes one takes it.

| Name      | Type                                 | Description                                                                                                                                                                 |
| --------- | ------------------------------------ | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `chunk()` | `Result<Option<Bytes>, StreamError>` | Waits for the next bytes; `None` at the end. While nobody asks, the other side is held back. Where one piece ends and the next begins says nothing about how they were sent |
| `bytes()` | `Result<Bytes, StreamError>`         | The whole body, however long, held in memory                                                                                                                                |

Dropping it before the end gives the rest up, and the other side hears it at once. So does dropping `fetch` itself.

A status is the word of the host's app, refusals included, and never an error. 503 also comes from a host that hasn't
called `serve`.

### `ClientConfig`

| Field          | Type             | Description                                                                                                                                                                                                                                                                      |
| -------------- | ---------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `state_folder` | `PathBuf`        | [The state folder](host.md#the-state-folder). It holds `hosts.json` instead of a roster                                                                                                                                                                                          |
| `key_store`    | `KeyStore`       | Where the secret key is kept, [as for a host](host.md#keystore)                                                                                                                                                                                                                  |
| `name`         | `String`         | What hosts show this device as, such as "Aning's phone". 1 to 64 characters, none a control character                                                                                                                                                                            |
| `relays`       | `RelayMode`      | The relays this device may be reached at, [as for a host](host.md#hostconfig). It reaches a host through the host's, except with `RelayMode::Disabled`, which leaves only direct paths. To use hosts' relays and none of your own, pass an empty list: `RelayMode::custom([])`   |
| `discovery`    | `Option<String>` | The web address of the discovery service, [as for a host](host.md#hostconfig), by which `find` looks for a host. It has to be the host's. `None` when there is none, and then hosts are joined by link alone. The service sees this device's IP address whenever a code is typed |

### `PairingLink`

Parses from the text of a pairing link, or of a ticket alone, with `text.parse()`. Spaces and line breaks anywhere in it
are dropped, since a terminal may wrap a copied link. Which site the link is on isn't checked: the system or the person
brought it here. Text that holds no ticket is refused with `InvalidLink`, and so is a ticket in a format this version
doesn't know.

| Name        | Type         | Description                                                         |
| ----------- | ------------ | ------------------------------------------------------------------- |
| `host_id()` | `EndpointId` | The identity of the host it leads to, to tell a host already joined |

### `ShortCode`

Parses from what a person typed, with `text.parse()`: [twelve digits](short-code.md#the-code), with spaces and hyphens
anywhere. Anything else is refused with `InvalidCode`, before anyone is asked. Prints as `4821 5932 0718`.

### `FoundHost`

The host that shows the code. It has proved the code, so nobody can pose as it.

| Name     | Type                            | Description                                                                                                                                                                                         |
| -------- | ------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `name()` | `&str`                          | The host's name, for the question: "Join Home computer?"                                                                                                                                            |
| `join()` | `Result<JoinedHost, PairError>` | Joins the host. Call it on the person's yes, as long as the code lasts. After `HostFailed` and `NotSaved` it can be called again; after any other error, find the host anew. `async`, takes `&self` |

Dropping it is the person's no: nothing is joined, and the code stays good. While it is there it keeps a connection to
the host open.

### `JoinedHost`

| Field    | Type         | Description                                    |
| -------- | ------------ | ---------------------------------------------- |
| `id`     | `EndpointId` | The host's identity                            |
| `name`   | `String`     | Shown to people. The host chose it             |
| `joined` | `SystemTime` | When this device paired with it, to the second |

### `Presence`

| Variant                       | When                                                                                                                                                                                                                        | What to tell the person       |
| ----------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------- |
| `Connecting`                  | The client has started, or has just paired with the host, and hasn't found out yet. For 12 seconds at most                                                                                                                  | Connecting                    |
| `Online { path, round_trip }` | The host answers. `path` is a `Path`: `Direct` from one device to the other, or `Relayed`. `round_trip` is a `Duration` in whole milliseconds, at least one                                                                 | Online, and the path          |
| `Offline`                     | It can't be reached: at once when the host stops, within 12 seconds when it vanishes. A computer that is off looks like a program that isn't running. The client goes on looking, so it turns `Online` again within seconds | Offline                       |
| `NotPaired`                   | The host doesn't trust this device any more                                                                                                                                                                                 | Join it again with a new link |

It says how things stood a moment ago. `Offline` is no reason not to try: a `connect` that gets through makes the client
look again at once.

### Errors

`PairError`, from `pair` and from `FoundHost::join`:

| Variant         | When                                                                                                             | What to tell the person                            |
| --------------- | ---------------------------------------------------------------------------------------------------------------- | -------------------------------------------------- |
| `Used`          | Another device has paired with this link                                                                         | Make a new link on the host                        |
| `Expired`       | It wasn't used in time                                                                                           | The same                                           |
| `Unknown`       | The host doesn't know this invitation: it was cancelled, or the host has restarted since                         | The same                                           |
| `Unreachable`   | The host didn't answer within 30 seconds, or the connection was lost before it did                               | Check that the host is running and both are online |
| `HostFailed`    | The host couldn't save the pairing. The link still works                                                         | Look at the host                                   |
| `NotUnderstood` | The host's answer makes no sense to this version                                                                 | Update both                                        |
| `NotSaved`      | The host trusts this device, but the list of joined hosts couldn't be written. Pairing again with the link works | Free some space, then use the same link again      |

`FindError`:

| Variant                | When                                                                                                              | What to tell the person                                                          |
| ---------------------- | ----------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------- |
| `NoDiscovery`          | The client was started without `discovery`                                                                        | Use the link                                                                     |
| `DiscoveryUnreachable` | The discovery service didn't answer within 10 seconds, or not as one does                                         | Check that this device is online, or use the link                                |
| `NotFound`             | No host shows a code that begins like this one, or this device's clock is off by an hour or more                  | The code isn't valid. Check it, or make a new one; check that the clock is right |
| `Wrong`                | A host shows a code that begins like this one and ends differently                                                | It isn't the code the host shows. Check it, or make a new one if it is           |
| `Void`                 | Wrong codes were tried three times, by whomever                                                                   | Make a new one on the host, or use its link                                      |
| `Used`                 | Another device has paired with this invitation                                                                    | Make a new one on the host                                                       |
| `Expired`              | It wasn't used in time, or was cancelled                                                                          | The same                                                                         |
| `Unreachable`          | The host didn't answer within 30 seconds, or the connection was lost before it did. It may be gone, with its code | Make a new one on the host, and check that both are online                       |
| `NotUnderstood`        | The host's answer makes no sense to this version                                                                  | Update both                                                                      |

`ConnectError`: `UnknownHost` when no joined host has this identity, and `Unreachable` with iroh's error when no
connection could be made. `StreamError`, from `fetch`, `open`, a `Body`, and from iroh's `ReadError`, `WriteError` and `ConnectionError`:

| Variant       | When                                                                                                     | What to tell the person                                     |
| ------------- | -------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------- |
| `UnknownHost` | No joined host has this identity                                                                         | Join the host first                                         |
| `Unreachable` | No connection could be made within 20 seconds, or the host doesn't speak this protocol. Nothing was sent | Check that the host is running and both are online          |
| `NotPaired`   | The host doesn't trust this device any more                                                              | Join it again with a new link                               |
| `Interrupted` | The host gave the stream up, or the connection was lost. The host may have acted on what was sent        | That it broke off; look at the host before sending it again |

`ForgetError`: `UnknownHost`, and `NotSaved` when the list couldn't be written.
[`StartError`](host.md#starterror) is the host's.

`Presence`, `PairError`, `FindError`, `ConnectError`, `StreamError` and `ForgetError` can gain variants,
and `JoinedHost` fields, in a compatible release.

## Example

Join a host with a link the person pasted, then send it a message:

```rust
use xshell_link_sdk::{Client, ClientConfig, KeyStore, PairingLink, http::Request, iroh::RelayMode};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = Client::start(ClientConfig {
        state_folder: "/home/aning/.local/state/my-app/link".into(),
        key_store: KeyStore::File,
        name: "Aning's laptop".to_owned(),
        relays: RelayMode::custom(["https://relay.example.com".parse()?]),
        discovery: Some("https://dns.example.com".to_owned()),
    })
    .await?;

    let mut text = String::new();
    println!("Paste the link:");
    std::io::stdin().read_line(&mut text)?;
    let link: PairingLink = text.parse()?;
    let host = client.pair(&link).await?;
    println!("Joined {}", host.name);

    let request = Request::post("/messages").body("hello".to_owned())?;
    let answer = client.fetch(host.id, request).await?;
    println!("{}", answer.status());
    println!("{}", String::from_utf8_lossy(&answer.into_body().bytes().await?));
    client.stop().await;
    Ok(())
}
```

Join a host with the short code the person typed, once they have seen whose it is:

```rust
use xshell_link_sdk::{Client, JoinedHost};

async fn join(client: &Client, typed: &str) -> Result<Option<JoinedHost>, Box<dyn std::error::Error>> {
    let found = client.find(&typed.parse()?).await?;
    println!("Join {}? (yes)", found.name());
    let mut answer = String::new();
    std::io::stdin().read_line(&mut answer)?;
    if answer.trim() != "yes" {
        return Ok(None);
    }
    Ok(Some(found.join().await?))
}
```

Follow what a host says for as long as it says something:

```rust
use xshell_link_sdk::{Client, StreamError, http::Request, iroh::EndpointId};

async fn follow(client: &Client, host: EndpointId) -> Result<(), StreamError> {
    let request = Request::get("/log").body(String::new()).expect("a valid request");
    let mut log = client.fetch(host, request).await?.into_body();
    while let Some(bytes) = log.chunk().await? {
        print!("{}", String::from_utf8_lossy(&bytes));
    }
    Ok(())
}
```

Show which hosts are online, on every change:

```rust
use xshell_link_sdk::{Client, Path, Presence};

async fn show(client: &Client) {
    let mut changes = client.changes();
    loop {
        for host in client.hosts() {
            let now = match client.presence(host.id) {
                Some(Presence::Online { path: Path::Direct, round_trip }) => {
                    format!("online, direct, {} ms", round_trip.as_millis())
                }
                Some(Presence::Online { round_trip, .. }) => {
                    format!("online, relayed, {} ms", round_trip.as_millis())
                }
                Some(Presence::Connecting) => "connecting".to_owned(),
                Some(Presence::NotPaired) => "has removed this device".to_owned(),
                _ => "offline".to_owned(),
            };
            println!("{}: {now}", host.name);
        }
        if !changes.next().await {
            return;
        }
    }
}
```

## `hosts.json`

```json
{
  "version": 1,
  "hosts": [
    {
      "id": "3b6a27bcceb6a42d62a3a8d02a6f0d73653215771de243a63ac048a18b59da29",
      "name": "Home computer",
      "joined": 1798000000,
      "addresses": [{ "Relay": "https://relay.example.com/" }, { "Ip": "192.168.1.20:52117" }]
    }
  ]
}
```

`addresses` are where the host was last known to be, as iroh writes its `TransportAddr`: at first those of the pairing
link, then [those the host tells](host.md#where-devices-find-it) each time the device connects. The file follows the
rules of [`roster.json`](host.md#rosterjson).
