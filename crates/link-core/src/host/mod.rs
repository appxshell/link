//! The host role: an always-on program that keeps a roster and, once pairing and connections are here, accepts devices.

use std::{error::Error, io, path::PathBuf};

use iroh::{EndpointId, SecretKey};

use crate::{
    identity::{IdentityError, KeyStore},
    private_folder::{PrivateFolder, PrivateFolderError},
    roster::{ChangeError, Device, Roster, RosterError},
};

/// A host: its identity and the devices it trusts.
///
/// It doesn't connect yet. Reading and changing it reads and writes small files on the calling thread.
///
/// ```no_run
/// use link_core::{Host, KeyStore};
///
/// fn main() -> Result<(), Box<dyn std::error::Error>> {
///     let mut host = Host::open("/var/lib/my-app/link", KeyStore::File)?;
///     println!("This host is {}", host.id());
///     for device in host.devices() {
///         println!("{} joined as {}", device.name, device.id);
///     }
///     if let Some(id) = host.devices().first().map(|device| device.id) {
///         host.rename(id, "Old phone")?;
///         let gone = host.revoke(id)?;
///         println!("{} is no longer trusted", gone.name);
///     }
///     Ok(())
/// }
/// ```
#[derive(Debug)]
pub struct Host {
    folder: PrivateFolder,
    key: SecretKey,
    roster: Roster,
}

/// Why a host can't start. It has changed nothing that was in the state folder.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum OpenError {
    /// Other users have access to the state folder.
    #[error("The state folder can be opened by other users. Set its mode to 700: {}", .0.display())]
    FolderShared(PathBuf),
    /// Other users have access to the key file.
    #[error("The key file can be read by other users. Set its mode to 600: {}", .0.display())]
    KeyShared(PathBuf),
    /// Other users have access to the roster file.
    #[error("The roster file can be opened by other users. Set its mode to 600: {}", .0.display())]
    RosterShared(PathBuf),
    /// The key file holds no key. Restore it from a backup: a new key is a new identity, and every device would have to
    /// pair again.
    #[error("The key file is damaged: {}", .0.display())]
    KeyDamaged(PathBuf),
    /// The roster file can't be read as a roster.
    #[error("The roster file is damaged: {}", path.display())]
    RosterDamaged {
        /// The roster file.
        path: PathBuf,
        /// What is wrong with it, and where.
        source: Box<dyn Error + Send + Sync>,
    },
    /// A newer link wrote the roster file.
    #[error("The roster file was written by a newer version (format {version}): {}", path.display())]
    RosterNewer {
        /// The roster file.
        path: PathBuf,
        /// The file's format version.
        version: u32,
    },
    /// Another host is running on this state folder.
    #[error("Another host is using the state folder: {}", .0.display())]
    InUse(PathBuf),
    /// The system refused to read or write.
    #[error("{}: {source}", path.display())]
    Io {
        /// The file or folder.
        path: PathBuf,
        /// The system's error.
        source: io::Error,
    },
}

impl Host {
    /// Opens the host that lives in `state_folder`, or makes a new one there: the folder if it is missing, and the key
    /// if `key_store` holds none.
    ///
    /// On Unix the folder and the files in it must be closed to other users. One host at a time can have a folder.
    pub fn open(state_folder: impl Into<PathBuf>, key_store: KeyStore) -> Result<Self, OpenError> {
        let folder = PrivateFolder::open(&state_folder.into())
            .map_err(|error| folder_error(error, OpenError::FolderShared))?;
        // The roster first: a host that can't start for it hasn't made a key yet.
        let roster = Roster::load(&folder).map_err(roster_error)?;
        let key = key_store.load(&folder).map_err(key_error)?;
        Ok(Self {
            folder,
            key,
            roster,
        })
    }

    /// This host's identity, by which devices know it.
    pub fn id(&self) -> EndpointId {
        self.key.public()
    }

    /// The devices this host trusts, the one that paired first at the front.
    pub fn devices(&self) -> &[Device] {
        self.roster.devices()
    }

    /// Changes the name a device is shown by. Spaces around it are dropped.
    pub fn rename(&mut self, id: EndpointId, name: &str) -> Result<(), ChangeError> {
        self.roster.rename(&self.folder, id, name)
    }

    /// Takes a device off the roster, for good: to come back it has to pair again. Returns what the roster knew of it,
    /// so that the app can delete what it kept for the device.
    pub fn revoke(&mut self, id: EndpointId) -> Result<Device, ChangeError> {
        self.roster.remove(&self.folder, id)
    }
}

fn folder_error(error: PrivateFolderError, shared_file: fn(PathBuf) -> OpenError) -> OpenError {
    match error {
        PrivateFolderError::FolderShared(path) => OpenError::FolderShared(path),
        PrivateFolderError::FileShared(path) => shared_file(path),
        PrivateFolderError::InUse(path) => OpenError::InUse(path),
        PrivateFolderError::Io { path, source } => OpenError::Io { path, source },
    }
}

fn key_error(error: IdentityError) -> OpenError {
    match error {
        IdentityError::Damaged(path) => OpenError::KeyDamaged(path),
        IdentityError::Folder(error) => folder_error(error, OpenError::KeyShared),
    }
}

fn roster_error(error: RosterError) -> OpenError {
    match error {
        RosterError::Damaged { path, source } => OpenError::RosterDamaged {
            path,
            source: source.into(),
        },
        RosterError::Newer { path, version } => OpenError::RosterNewer { path, version },
        RosterError::Folder(error) => folder_error(error, OpenError::RosterShared),
    }
}
