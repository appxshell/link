# Host, in Rust

`link_core::Host`. So far it has its identity and its roster; it doesn't pair or connect yet.

## Usage

For the always-on program that a person's devices will connect to. It keeps the secret key that makes the program the
same device on every start, and the roster of the devices it trusts.

Search terms: server, daemon, headless, trusted devices, device list, unpair, forget a device.

## When not to use

| Need                                                  | Use instead                                                                                            |
| ----------------------------------------------------- | ------------------------------------------------------------------------------------------------------ |
| Join a host and connect to it from another device     | The client, which doesn't exist yet: [Interfaces](../design/interfaces.md#client-in-rust)              |
| Store permissions, push tokens or settings by device  | The app's own storage, keyed by `Device::id`                                                           |
| Look at a running host's devices from another process | Ask the running program: a state folder has one host at a time, and its files are never edited by hand |

## API

### Functions

| Name                                  | Type                          | Description                                                                                                                                                                                     |
| ------------------------------------- | ----------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `Host::open(state_folder, key_store)` | `Result<Host, OpenError>`     | Opens the host that lives in the folder, or makes a new one there. Makes the folder when it is missing, and the key when the key store has none. The folder is held until the `Host` is dropped |
| `Host::id()`                          | `EndpointId`                  | This host's identity                                                                                                                                                                            |
| `Host::devices()`                     | `&[Device]`                   | The roster, the device that paired first at the front                                                                                                                                           |
| `Host::rename(id, name)`              | `Result<(), ChangeError>`     | Changes a device's name. Drops the spaces around it; 1 to 64 characters are left, none a control character                                                                                      |
| `Host::revoke(id)`                    | `Result<Device, ChangeError>` | Takes a device off the roster and returns what the roster knew of it, so the app can delete what it kept for the device                                                                         |

They read and write small files on the calling thread. `rename` and `revoke` have saved the change when they return; on
an error nothing has changed.

### `KeyStore`

| Variant         | Where the key is                                                                                                                          |
| --------------- | ----------------------------------------------------------------------------------------------------------------------------------------- |
| `File`          | `identity.key` in the state folder, made on first start                                                                                   |
| `Supplied(key)` | With the embedding program, which brings the same `SecretKey` on every start. link writes it nowhere, and doesn't look for `identity.key` |

### `Device`

| Field         | Type                 | Description                                                                 |
| ------------- | -------------------- | --------------------------------------------------------------------------- |
| `id`          | `EndpointId`         | The device's identity                                                       |
| `name`        | `String`             | Shown to people                                                             |
| `platform`    | `Platform`           | `Android`, `Ios`, `Linux`, `Macos`, `Windows`, or `Unknown` for a newer one |
| `joined`      | `SystemTime`         | When it paired, to the second                                               |
| `last_online` | `Option<SystemTime>` | When the host last had it connected; `None` when it hasn't since it paired  |

### `OpenError`

Its message is a sentence for the person who runs the program, with the path in it. Print it with `{error}`: an error
returned from `main` prints as Rust's debug text instead. A host that can't open leaves the
files in the folder as they are.

| Variant         | When                                                                                                                    |
| --------------- | ----------------------------------------------------------------------------------------------------------------------- |
| `FolderShared`  | Other users have access to the state folder. "The state folder can be opened by other users. Set its mode to 700: …"    |
| `KeyShared`     | Other users have access to the key file. "The key file can be read by other users. Set its mode to 600: …"              |
| `RosterShared`  | Other users have access to the roster file                                                                              |
| `KeyDamaged`    | The key file holds no key. It is never replaced: a new key is a new identity, and every device would have to pair again |
| `RosterDamaged` | The roster file isn't a roster                                                                                          |
| `RosterNewer`   | A newer link wrote the roster file in a format this one doesn't know                                                    |
| `InUse`         | Another host is running on this state folder                                                                            |
| `Io`            | The system refused to read or write                                                                                     |

### `ChangeError`

| Variant         | When                                                              |
| --------------- | ----------------------------------------------------------------- |
| `UnknownDevice` | No device on the roster has this identity                         |
| `InvalidName`   | The name is empty, over 64 characters, or has a control character |
| `NotSaved`      | The roster file couldn't be written                               |

`KeyStore`, `Platform`, `OpenError` and `ChangeError` can gain variants, and `Device` fields, in a compatible release.

## Examples

Open a host and list its devices, or say why it can't start:

```rust
use link_core::{Host, KeyStore};

fn main() {
    let host = Host::open("/var/lib/my-app/link", KeyStore::File).unwrap_or_else(|error| {
        eprintln!("{error}");
        std::process::exit(1);
    });
    println!("This host is {}", host.id());
    for device in host.devices() {
        println!("{} ({})", device.name, device.id);
    }
}
```

Bring the key from a systemd credential or a Docker secret. The text is what `identity.key` holds, 64 hexadecimal
digits:

```rust
use link_core::{Host, KeyStore, iroh::SecretKey};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let key: SecretKey = std::fs::read_to_string("/run/secrets/link-key")?.trim_end().parse()?;
    let host = Host::open("/var/lib/my-app/link", KeyStore::Supplied(key))?;
    println!("This host is {}", host.id());
    Ok(())
}
```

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
refuses the file with `RosterNewer`.
