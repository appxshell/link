//! A host's own list of the devices it trusts, and the file it lives in.

use std::{sync::Arc, time::SystemTime};

use iroh::EndpointId;
use serde::{Deserialize, Serialize};

use crate::{
    name,
    private_folder::{PrivateFolder, PrivateFolderError},
    saved_list::{ListFile, SavedList, SavedListError, unix_seconds},
};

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
    /// When a connection of its last began or ended, to the second; `None` when it hasn't connected since it paired.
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

impl Platform {
    /// The system this program was built for.
    pub(crate) const fn current() -> Self {
        if cfg!(target_os = "android") {
            Self::Android
        } else if cfg!(target_os = "ios") {
            Self::Ios
        } else if cfg!(target_os = "linux") {
            Self::Linux
        } else if cfg!(target_os = "macos") {
            Self::Macos
        } else if cfg!(target_os = "windows") {
            Self::Windows
        } else {
            Self::Unknown
        }
    }
}

/// Why a change to a device was refused. Nothing has changed when it is returned.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum ChangeError {
    /// No device on the roster has this identity.
    #[error("no device on the roster has the identity {0}")]
    UnknownDevice(EndpointId),
    /// The name is empty, longer than 64 characters, or has a control character.
    #[error(
        "a name has 1 to {} characters, none of them a control character",
        name::MAX
    )]
    InvalidName,
    /// The roster file couldn't be written.
    #[error("the roster could not be saved: {0}")]
    NotSaved(#[source] Box<dyn std::error::Error + Send + Sync>),
}

impl From<PrivateFolderError> for ChangeError {
    fn from(error: PrivateFolderError) -> Self {
        Self::NotSaved(error.into())
    }
}

#[derive(Debug, Serialize, Deserialize)]
struct RosterFile {
    version: u32,
    devices: Vec<Device>,
}

impl ListFile for RosterFile {
    type Entry = Device;
    const NAME: &'static str = "roster.json";
    const VERSION: u32 = 1;

    fn new(version: u32, devices: Vec<Device>) -> Self {
        Self { version, devices }
    }

    fn into_entries(self) -> Vec<Device> {
        self.devices
    }
}

/// The roster. Each change is saved before it counts.
#[derive(Debug)]
pub(crate) struct Roster(Arc<SavedList<RosterFile>>);

impl Roster {
    /// Reads the roster, empty when there is no file yet.
    pub(crate) fn load(folder: Arc<PrivateFolder>) -> Result<Self, SavedListError> {
        SavedList::load(folder).map(|list| Self(Arc::new(list)))
    }

    pub(crate) fn devices(&self) -> Vec<Device> {
        self.0.entries()
    }

    pub(crate) fn device(&self, id: EndpointId) -> Option<Device> {
        self.0
            .read(|devices| devices.iter().find(|device| device.id == id).cloned())
    }

    /// Adds a device that has just paired. One that is already on the roster has paired again: it takes the new name,
    /// platform and time.
    pub(crate) async fn add(
        &self,
        id: EndpointId,
        name: &str,
        platform: Platform,
    ) -> Result<Device, ChangeError> {
        let device = Device {
            id,
            name: name::showable(name).ok_or(ChangeError::InvalidName)?,
            platform,
            joined: unix_seconds::now(),
            last_online: None,
        };
        self.0
            .change(move |devices| {
                devices.retain(|known| known.id != id);
                devices.push(device.clone());
                Ok(device)
            })
            .await
    }

    pub(crate) async fn rename(&self, id: EndpointId, name: &str) -> Result<(), ChangeError> {
        let name = name::showable(name).ok_or(ChangeError::InvalidName)?;
        self.0
            .change(move |devices| {
                let index = index_of(devices, id)?;
                devices[index].name = name;
                Ok(())
            })
            .await
    }

    /// Takes a device off the roster and returns what the roster knew of it.
    pub(crate) async fn remove(&self, id: EndpointId) -> Result<Device, ChangeError> {
        self.0
            .change(move |devices| Ok(devices.remove(index_of(devices, id)?)))
            .await
    }

    /// Notes that a device's connection began or ended just now.
    pub(crate) async fn seen(&self, id: EndpointId) -> Result<(), ChangeError> {
        self.0
            .change(move |devices| {
                let index = index_of(devices, id)?;
                devices[index].last_online = Some(unix_seconds::now());
                Ok(())
            })
            .await
    }
}

fn index_of(devices: &[Device], id: EndpointId) -> Result<usize, ChangeError> {
    devices
        .iter()
        .position(|device| device.id == id)
        .ok_or(ChangeError::UnknownDevice(id))
}
