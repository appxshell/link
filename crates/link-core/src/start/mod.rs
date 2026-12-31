//! Why a host or a client can't start.

use std::{error::Error, io, path::PathBuf};

use crate::{
    identity::IdentityError, name, private_folder::PrivateFolderError, saved_list::SavedListError,
};

/// Why a [`Host`](crate::Host) or a [`Client`](crate::Client) can't start. What was in the state folder is unchanged.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum StartError {
    /// Other users have access to the state folder.
    #[error("The state folder can be opened by other users. Set its mode to 700: {}", .0.display())]
    FolderShared(PathBuf),
    /// Other users have access to a file in the state folder.
    #[error("The file can be opened by other users. Set its mode to 600: {}", .0.display())]
    FileShared(PathBuf),
    /// The key file holds no key. Restore it from a backup: a new key is a new identity, and every pairing would have to
    /// be redone.
    #[error("The key file is damaged: {}", .0.display())]
    KeyDamaged(PathBuf),
    /// The file of the roster, or of the joined hosts, can't be read as one.
    #[error("The file is damaged: {}: {source}", path.display())]
    FileDamaged {
        /// The file.
        path: PathBuf,
        /// What is wrong with it, and where.
        source: Box<dyn Error + Send + Sync>,
    },
    /// A newer link wrote the file.
    #[error("The file was written by a newer version (format {version}): {}", path.display())]
    FileNewer {
        /// The file.
        path: PathBuf,
        /// The file's format version.
        version: u32,
    },
    /// Another host or client is running on this state folder.
    #[error("Another program is using the state folder: {}", .0.display())]
    InUse(PathBuf),
    /// The system refused to read or write.
    #[error("{}: {source}", path.display())]
    Io {
        /// The file or folder.
        path: PathBuf,
        /// The system's error.
        source: io::Error,
    },
    /// The host's or device's own name is empty, longer than 64 characters, or has a control character.
    #[error(
        "The name must have 1 to {} characters, none of them a control character",
        name::MAX
    )]
    InvalidName,
    /// The pairing page isn't an `https` address, or already has a `#`.
    #[error("The pairing page must be an https address with no #: {0}")]
    InvalidPairingPage(String),
    /// The discovery service's address is no web address, or has a `?` or a `#`.
    #[error("The discovery service must be a web address with no ? or #: {0}")]
    InvalidDiscovery(String),
    /// An ALPN that only link itself may use.
    #[error("The protocol name is reserved, choose one that doesn't start with xshell/link/: {0}")]
    ReservedAlpn(String),
    /// The system gave no UDP socket.
    #[error("The network can't be used: {0}")]
    Network(#[source] Box<dyn Error + Send + Sync>),
}

impl From<PrivateFolderError> for StartError {
    fn from(error: PrivateFolderError) -> Self {
        match error {
            PrivateFolderError::FolderShared(path) => Self::FolderShared(path),
            PrivateFolderError::FileShared(path) => Self::FileShared(path),
            PrivateFolderError::InUse(path) => Self::InUse(path),
            PrivateFolderError::Io { path, source } => Self::Io { path, source },
        }
    }
}

impl From<IdentityError> for StartError {
    fn from(error: IdentityError) -> Self {
        match error {
            IdentityError::Damaged(path) => Self::KeyDamaged(path),
            IdentityError::Folder(error) => error.into(),
        }
    }
}

impl From<SavedListError> for StartError {
    fn from(error: SavedListError) -> Self {
        match error {
            SavedListError::Damaged { path, source } => Self::FileDamaged {
                path,
                source: source.into(),
            },
            SavedListError::Newer { path, version } => Self::FileNewer { path, version },
            SavedListError::Folder(error) => error.into(),
        }
    }
}
