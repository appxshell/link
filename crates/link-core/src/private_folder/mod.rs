//! The state folder: one that only the user running the app can open, held by one host or client at a time.
//!
//! It holds the key, and a host's roster or a client's joined hosts. Whoever reads the key can pose as this device, and
//! whoever writes the roster can add a device that the host trusts, so all get the same protection, and nothing else in
//! link touches files.

use std::{
    fs::{self, File, TryLockError},
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

/// The file whose lock says that the folder is in use. It stays empty.
const LOCK: &str = "in-use.lock";

/// An open state folder. Dropping it lets another process open it.
#[derive(Debug)]
pub(crate) struct PrivateFolder {
    path: PathBuf,
    _lock: File,
}

/// Why a private folder, or a file in it, can't be used.
#[derive(Debug, thiserror::Error)]
pub(crate) enum PrivateFolderError {
    #[error("others can open {0}")]
    FolderShared(PathBuf),
    #[error("others can open {0}")]
    FileShared(PathBuf),
    #[error("{0} is in use")]
    InUse(PathBuf),
    #[error("{path}: {source}")]
    Io { path: PathBuf, source: io::Error },
}

impl PrivateFolder {
    /// Opens the folder at `path`, made first if it isn't there, and holds it until dropped.
    pub(crate) fn open(path: &Path) -> Result<Self, PrivateFolderError> {
        create(path).map_err(at(path))?;
        if shared(&fs::metadata(path).map_err(at(path))?) {
            return Err(PrivateFolderError::FolderShared(path.to_owned()));
        }
        let lock_path = path.join(LOCK);
        let lock = File::options()
            .write(true)
            .create(true)
            .truncate(false)
            .open(&lock_path)
            .map_err(at(&lock_path))?;
        match lock.try_lock() {
            Ok(()) => {}
            Err(TryLockError::WouldBlock) => {
                return Err(PrivateFolderError::InUse(path.to_owned()));
            }
            // Android has no such lock, and there an app is one process anyway.
            Err(TryLockError::Error(error)) if error.kind() == io::ErrorKind::Unsupported => {}
            Err(TryLockError::Error(source)) => return Err(at(&lock_path)(source)),
        }
        Ok(Self {
            path: path.to_owned(),
            _lock: lock,
        })
    }

    /// Where the file `name` is.
    pub(crate) fn path_of(&self, name: &str) -> PathBuf {
        self.path.join(name)
    }

    /// The bytes of the file `name`, or `None` when there is none.
    pub(crate) fn read(&self, name: &str) -> Result<Option<Vec<u8>>, PrivateFolderError> {
        let path = self.path_of(name);
        let mut file = match File::open(&path) {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(at(&path)(error)),
        };
        if shared(&file.metadata().map_err(at(&path))?) {
            return Err(PrivateFolderError::FileShared(path));
        }
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).map_err(at(&path))?;
        Ok(Some(bytes))
    }

    /// Makes `bytes` the whole of the file `name`. After a crash or a full disk the file is either the old one or the
    /// new one, never a part of either.
    pub(crate) fn write(&self, name: &str, bytes: &[u8]) -> Result<(), PrivateFolderError> {
        let path = self.path_of(name);
        let new = self.path_of(&format!("{name}.new"));
        self.replace(&path, &new, bytes).map_err(at(&path))
    }

    fn replace(&self, path: &Path, new: &Path, bytes: &[u8]) -> io::Result<()> {
        // A leftover from a crash may have any mode, so the new file never reuses it.
        match fs::remove_file(new) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }
        let mut options = File::options();
        options.write(true).create_new(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        let mut file = options.open(new)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        fs::rename(new, path)?;
        // The rename itself reaches the disk with the folder. Windows has no way to ask for that.
        #[cfg(unix)]
        File::open(&self.path)?.sync_all()?;
        Ok(())
    }
}

fn at(path: &Path) -> impl FnOnce(io::Error) -> PrivateFolderError {
    move |source| PrivateFolderError::Io {
        path: path.to_owned(),
        source,
    }
}

/// Runs `work`, which reads or writes files, where it holds up no other task. It runs to its end even when nobody waits
/// for this future any more.
pub(crate) async fn blocking<R: Send + 'static>(work: impl FnOnce() -> R + Send + 'static) -> R {
    match tokio::task::spawn_blocking(work).await {
        Ok(result) => result,
        Err(error) => match error.try_into_panic() {
            Ok(panic) => std::panic::resume_unwind(panic),
            // The runtime is shutting down, and drops this future too.
            Err(_) => std::future::pending().await,
        },
    }
}

/// Makes the folder and the ones above it that are missing. Only those it makes get the private mode.
fn create(path: &Path) -> io::Result<()> {
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(path)
}

/// Whether anyone but the owner has any access.
#[cfg(unix)]
fn shared(metadata: &fs::Metadata) -> bool {
    std::os::unix::fs::PermissionsExt::mode(&metadata.permissions()) & 0o077 != 0
}

/// Windows has no mode to read: a folder in the user's profile is already closed to other users.
#[cfg(not(unix))]
fn shared(_: &fs::Metadata) -> bool {
    false
}
