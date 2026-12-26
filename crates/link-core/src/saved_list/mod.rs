//! A list that is always the same in memory as in its file in the private folder.

pub(crate) mod unix_seconds;

use std::{
    path::PathBuf,
    sync::{Arc, Mutex, PoisonError, RwLock},
};

use serde::{Deserialize, Serialize, de::DeserializeOwned};

use crate::private_folder::{PrivateFolder, PrivateFolderError, blocking};

/// A list's file: a JSON object that holds the list, and beside it `version`, the number of the file's format. A change
/// that an older link would misread takes the next number.
pub(crate) trait ListFile: Serialize + DeserializeOwned + Send + 'static {
    /// What the list holds.
    type Entry: Clone + Send + Sync + 'static;
    /// The file's name.
    const NAME: &'static str;
    /// The newest format this link knows, which it writes.
    const VERSION: u32;

    fn new(version: u32, entries: Vec<Self::Entry>) -> Self;
    fn into_entries(self) -> Vec<Self::Entry>;
}

/// Why a list can't be read.
#[derive(Debug, thiserror::Error)]
pub(crate) enum SavedListError {
    #[error("{path} holds no such list: {source}")]
    Damaged {
        path: PathBuf,
        source: serde_json::Error,
    },
    #[error("{path} has format {version}")]
    Newer { path: PathBuf, version: u32 },
    #[error(transparent)]
    Folder(#[from] PrivateFolderError),
}

/// The list in memory. Reading it never waits for the disk.
#[derive(Debug)]
pub(crate) struct SavedList<F: ListFile> {
    folder: Arc<PrivateFolder>,
    /// Held while the file is written, on the blocking pool, so that changes happen one after the other. Only other
    /// changes wait for it.
    changing: Mutex<()>,
    entries: RwLock<Vec<F::Entry>>,
}

#[derive(Deserialize)]
struct Version {
    version: u32,
}

impl<F: ListFile> SavedList<F> {
    /// Reads the list, empty when there is no file yet. A file it can't read is left as it is.
    pub(crate) fn load(folder: Arc<PrivateFolder>) -> Result<Self, SavedListError> {
        let entries = match folder.read(F::NAME)? {
            None => Vec::new(),
            Some(bytes) => read::<F>(&bytes, || folder.path_of(F::NAME))?,
        };
        Ok(Self {
            folder,
            changing: Mutex::new(()),
            entries: RwLock::new(entries),
        })
    }

    /// A copy of the list as it is now.
    pub(crate) fn entries(&self) -> Vec<F::Entry> {
        self.read(<[F::Entry]>::to_vec)
    }

    /// What `look` makes of the list as it is now.
    pub(crate) fn read<R>(&self, look: impl FnOnce(&[F::Entry]) -> R) -> R {
        look(&self.entries.read().unwrap_or_else(PoisonError::into_inner))
    }

    /// Waits for a change that is being saved.
    pub(crate) async fn at_rest(self: &Arc<Self>) {
        let list = Arc::clone(self);
        blocking(move || drop(list.changing.lock().unwrap_or_else(PoisonError::into_inner))).await;
    }

    /// Lets `edit` change the list and saves it. The list changes only when `edit` and the file both succeed, and does
    /// so even when nobody waits for this future any more.
    pub(crate) async fn change<R, E>(
        self: &Arc<Self>,
        edit: impl FnOnce(&mut Vec<F::Entry>) -> Result<R, E> + Send + 'static,
    ) -> Result<R, E>
    where
        R: Send + 'static,
        E: From<PrivateFolderError> + Send + 'static,
    {
        let list = Arc::clone(self);
        blocking(move || {
            let _changing = list.changing.lock().unwrap_or_else(PoisonError::into_inner);
            let mut entries = list.entries();
            let result = edit(&mut entries)?;
            list.folder.write(F::NAME, &print::<F>(entries.clone()))?;
            *list.entries.write().unwrap_or_else(PoisonError::into_inner) = entries;
            Ok(result)
        })
        .await
    }
}

fn read<F: ListFile>(
    bytes: &[u8],
    path: impl Fn() -> PathBuf,
) -> Result<Vec<F::Entry>, SavedListError> {
    let damaged = |source| SavedListError::Damaged {
        path: path(),
        source,
    };
    // The version first: the rest of a newer file may not have this shape.
    let Version { version } = serde_json::from_slice(bytes).map_err(damaged)?;
    if version > F::VERSION {
        return Err(SavedListError::Newer {
            path: path(),
            version,
        });
    }
    let file: F = serde_json::from_slice(bytes).map_err(damaged)?;
    Ok(file.into_entries())
}

fn print<F: ListFile>(entries: Vec<F::Entry>) -> Vec<u8> {
    let mut bytes = serde_json::to_vec_pretty(&F::new(F::VERSION, entries))
        .expect("a list's fields are text, numbers and lists of them, which JSON always holds");
    bytes.push(b'\n');
    bytes
}
