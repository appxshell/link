//! A host's own list of the devices it trusts, and the file it lives in.

use std::{
    path::PathBuf,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use iroh::EndpointId;
use serde::{Deserialize, Serialize};

use crate::private_folder::{PrivateFolder, PrivateFolderError};

const ROSTER_FILE: &str = "roster.json";

/// The version of the file's format. A change that an older link would misread takes the next one.
const VERSION: u32 = 1;

/// The longest name, in characters. Names come from other devices, so they have a limit.
const MAX_NAME: usize = 64;

/// A device on a host's roster. What an app keeps about it, the app stores itself, by [`id`](Self::id).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Device {
    /// The device's identity.
    pub id: EndpointId,
    /// Its name, shown to people.
    pub name: String,
    /// Its system.
    pub platform: Platform,
    /// When it paired, to the second.
    #[serde(with = "unix_seconds")]
    pub joined: SystemTime,
    /// When the host last had it connected, to the second; `None` when it hasn't connected since it paired.
    #[serde(default, with = "unix_seconds::option")]
    pub last_online: Option<SystemTime>,
}

/// A device's system.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[non_exhaustive]
pub enum Platform {
    /// Android.
    Android,
    /// iOS and iPadOS.
    Ios,
    /// Linux.
    Linux,
    /// macOS.
    Macos,
    /// Windows.
    Windows,
    /// One this version of link doesn't know.
    #[serde(other)]
    Unknown,
}

/// Why a change to a device was refused. Nothing has changed when it is returned.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum ChangeError {
    /// No device on the roster has this identity.
    #[error("no device on the roster has the identity {0}")]
    UnknownDevice(EndpointId),
    /// The name is empty, longer than 64 characters, or has a control character.
    #[error("a name has 1 to {MAX_NAME} characters, none of them a control character")]
    InvalidName,
    /// The roster file couldn't be written.
    #[error("the roster could not be saved: {0}")]
    NotSaved(#[source] Box<dyn std::error::Error + Send + Sync>),
}

/// Why the roster can't be read.
#[derive(Debug, thiserror::Error)]
pub(crate) enum RosterError {
    #[error("{path} holds no roster: {source}")]
    Damaged {
        path: PathBuf,
        source: serde_json::Error,
    },
    #[error("{path} has format {version}")]
    Newer { path: PathBuf, version: u32 },
    #[error(transparent)]
    Folder(#[from] PrivateFolderError),
}

/// The roster in memory, always the same as its file.
#[derive(Debug)]
pub(crate) struct Roster {
    devices: Vec<Device>,
}

#[derive(Deserialize)]
struct Version {
    version: u32,
}

#[derive(Deserialize)]
struct Contents {
    devices: Vec<Device>,
}

#[derive(Serialize)]
struct File<'a> {
    version: u32,
    devices: &'a [Device],
}

impl Roster {
    /// Reads the roster, empty when there is no file yet. A file it can't read is left as it is.
    pub(crate) fn load(folder: &PrivateFolder) -> Result<Self, RosterError> {
        let Some(bytes) = folder.read(ROSTER_FILE)? else {
            return Ok(Self {
                devices: Vec::new(),
            });
        };
        // The version first: the rest of a newer file may not have this shape.
        let path = || folder.path_of(ROSTER_FILE);
        let damaged = |source| RosterError::Damaged {
            path: path(),
            source,
        };
        let Version { version } = serde_json::from_slice(&bytes).map_err(damaged)?;
        if version > VERSION {
            return Err(RosterError::Newer {
                path: path(),
                version,
            });
        }
        let Contents { devices } = serde_json::from_slice(&bytes).map_err(damaged)?;
        Ok(Self { devices })
    }

    pub(crate) fn devices(&self) -> &[Device] {
        &self.devices
    }

    /// Adds a device that has just paired. One that is already on the roster has paired again: it takes the new name,
    /// platform and time.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "pairing, the next step, is what adds devices")
    )]
    pub(crate) fn add(
        &mut self,
        folder: &PrivateFolder,
        id: EndpointId,
        name: &str,
        platform: Platform,
        joined: SystemTime,
    ) -> Result<(), ChangeError> {
        let device = Device {
            id,
            name: valid_name(name)?,
            platform,
            joined: to_the_second(joined),
            last_online: None,
        };
        let mut devices = self.devices.clone();
        devices.retain(|known| known.id != id);
        devices.push(device);
        self.save(folder, devices)
    }

    pub(crate) fn rename(
        &mut self,
        folder: &PrivateFolder,
        id: EndpointId,
        name: &str,
    ) -> Result<(), ChangeError> {
        let index = self.index_of(id)?;
        let mut devices = self.devices.clone();
        devices[index].name = valid_name(name)?;
        self.save(folder, devices)
    }

    /// Takes a device off the roster and returns what the roster knew of it.
    pub(crate) fn remove(
        &mut self,
        folder: &PrivateFolder,
        id: EndpointId,
    ) -> Result<Device, ChangeError> {
        let index = self.index_of(id)?;
        let mut devices = self.devices.clone();
        let device = devices.remove(index);
        self.save(folder, devices)?;
        Ok(device)
    }

    fn index_of(&self, id: EndpointId) -> Result<usize, ChangeError> {
        self.devices
            .iter()
            .position(|device| device.id == id)
            .ok_or(ChangeError::UnknownDevice(id))
    }

    /// Writes the file, and only then takes `devices` on: a change that couldn't be saved never seems to have worked.
    fn save(&mut self, folder: &PrivateFolder, devices: Vec<Device>) -> Result<(), ChangeError> {
        let file = File {
            version: VERSION,
            devices: &devices,
        };
        let mut bytes = serde_json::to_vec_pretty(&file)
            .map_err(|error| ChangeError::NotSaved(error.into()))?;
        bytes.push(b'\n');
        folder
            .write(ROSTER_FILE, &bytes)
            .map_err(|error| ChangeError::NotSaved(error.into()))?;
        self.devices = devices;
        Ok(())
    }
}

/// `name` without the spaces around it. Names reach terminals and logs, so nothing in one may act there.
fn valid_name(name: &str) -> Result<String, ChangeError> {
    let name = name.trim();
    let length = name.chars().count();
    if length == 0 || length > MAX_NAME || name.chars().any(char::is_control) {
        return Err(ChangeError::InvalidName);
    }
    Ok(name.to_owned())
}

/// What the file keeps of a time, so that a device reads the same before and after a restart.
fn to_the_second(time: SystemTime) -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(seconds(time))
}

fn seconds(time: SystemTime) -> u64 {
    // A clock before 1970 is a clock that isn't set.
    time.duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

/// Times as whole seconds since 1970.
mod unix_seconds {
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    use serde::{Deserialize, Deserializer, Serializer, de::Error};

    pub(super) fn serialize<S: Serializer>(time: &SystemTime, to: S) -> Result<S::Ok, S::Error> {
        to.serialize_u64(super::seconds(*time))
    }

    pub(super) fn deserialize<'de, D: Deserializer<'de>>(from: D) -> Result<SystemTime, D::Error> {
        time(u64::deserialize(from)?)
    }

    fn time<E: Error>(seconds: u64) -> Result<SystemTime, E> {
        UNIX_EPOCH
            .checked_add(Duration::from_secs(seconds))
            .ok_or_else(|| E::custom("a time this system can't hold"))
    }

    pub(super) mod option {
        use super::{Deserialize, Deserializer, Serializer, SystemTime};

        pub(in super::super) fn serialize<S: Serializer>(
            time: &Option<SystemTime>,
            to: S,
        ) -> Result<S::Ok, S::Error> {
            match time {
                Some(time) => super::serialize(time, to),
                None => to.serialize_none(),
            }
        }

        pub(in super::super) fn deserialize<'de, D: Deserializer<'de>>(
            from: D,
        ) -> Result<Option<SystemTime>, D::Error> {
            Option::<u64>::deserialize(from)?
                .map(super::time)
                .transpose()
        }
    }
}

#[cfg(test)]
mod tests {
    use iroh::SecretKey;

    use super::*;

    // Only pairing adds devices, and there is none yet. Once there is, these go through `Host` as the rest do.

    #[test]
    fn a_device_is_still_there_after_a_restart() {
        let folder = tempfile::tempdir().unwrap();
        let folder = PrivateFolder::open(&folder.path().join("state")).unwrap();
        let mut roster = Roster::load(&folder).unwrap();
        let phone = SecretKey::generate().public();

        roster
            .add(
                &folder,
                phone,
                " Aning's phone ",
                Platform::Ios,
                SystemTime::now(),
            )
            .unwrap();

        let again = Roster::load(&folder).unwrap();
        assert_eq!(again.devices(), roster.devices());
        assert_eq!(again.devices()[0].id, phone);
        assert_eq!(again.devices()[0].name, "Aning's phone");
        assert_eq!(again.devices()[0].last_online, None);
    }

    #[test]
    fn pairing_again_replaces_the_device() {
        let folder = tempfile::tempdir().unwrap();
        let folder = PrivateFolder::open(&folder.path().join("state")).unwrap();
        let mut roster = Roster::load(&folder).unwrap();
        let phone = SecretKey::generate().public();

        for name in ["Old name", "New name"] {
            roster
                .add(&folder, phone, name, Platform::Android, SystemTime::now())
                .unwrap();
        }

        assert_eq!(roster.devices().len(), 1);
        assert_eq!(roster.devices()[0].name, "New name");
    }
}
