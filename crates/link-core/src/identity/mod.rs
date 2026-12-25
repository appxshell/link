//! This device's identity: the secret key made on first start, and where it is kept.

use std::{fmt::Write, path::PathBuf};

use iroh::SecretKey;

use crate::private_folder::{PrivateFolder, PrivateFolderError};

/// The key's file in the state folder: 64 hexadecimal digits and a line end.
const KEY_FILE: &str = "identity.key";

/// Where an app's secret key is kept.
#[derive(Debug, Clone)]
#[expect(
    clippy::large_enum_variant,
    reason = "made once per start, so a box would only be in the caller's way"
)]
#[non_exhaustive]
pub enum KeyStore {
    /// `identity.key` in the state folder, made on first start and readable only by the user. For a program with no
    /// system keychain, such as a server on headless Linux or in Docker.
    File,
    /// A key the embedding program brings, such as one from a systemd credential or a Docker secret. link keeps no
    /// copy, so the program must bring the same one on every start.
    Supplied(SecretKey),
}

/// Why the key can't be used.
#[derive(Debug, thiserror::Error)]
pub(crate) enum IdentityError {
    #[error("{0} holds no key")]
    Damaged(PathBuf),
    #[error(transparent)]
    Folder(#[from] PrivateFolderError),
}

impl KeyStore {
    /// Reads the key, making it first when there is none.
    pub(crate) fn load(&self, folder: &PrivateFolder) -> Result<SecretKey, IdentityError> {
        match self {
            Self::Supplied(key) => Ok(key.clone()),
            Self::File => match folder.read(KEY_FILE)? {
                // A damaged file is never replaced: a new key would make this a device that nobody has paired with.
                Some(bytes) => {
                    parse(&bytes).ok_or_else(|| IdentityError::Damaged(folder.path_of(KEY_FILE)))
                }
                None => {
                    let key = SecretKey::generate();
                    folder.write(KEY_FILE, print(&key).as_bytes())?;
                    Ok(key)
                }
            },
        }
    }
}

fn parse(bytes: &[u8]) -> Option<SecretKey> {
    str::from_utf8(bytes).ok()?.trim_end().parse().ok()
}

fn print(key: &SecretKey) -> String {
    let mut text = String::with_capacity(65);
    for byte in key.to_bytes() {
        write!(text, "{byte:02x}").expect("writing to a String never fails");
    }
    text.push('\n');
    text
}
