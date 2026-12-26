//! The files that an application keeps for the user who runs it.

use std::env;
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde::de::DeserializeOwned;
use tempfile::NamedTempFile;
use tracing::warn;

/// Where an application keeps what must last. `None` without a home.
pub fn state(application: &str) -> Option<PathBuf> {
    #[cfg(windows)]
    let state = directory("LOCALAPPDATA", "AppData\\Local");
    #[cfg(not(windows))]
    let state = directory("XDG_STATE_HOME", ".local/state");
    Some(state?.join(application))
}

/// Where an application keeps the copies that the user asked for. `None` without
/// a home.
pub fn data(application: &str) -> Option<PathBuf> {
    #[cfg(windows)]
    return Some(state(application)?.join("data"));
    #[cfg(not(windows))]
    Some(directory("XDG_DATA_HOME", ".local/share")?.join(application))
}

/// Where an application keeps what it can find again. `None` without a home.
pub fn cache(application: &str) -> Option<PathBuf> {
    #[cfg(windows)]
    return Some(state(application)?.join("cache"));
    #[cfg(not(windows))]
    Some(directory("XDG_CACHE_HOME", ".cache")?.join(application))
}

fn directory(variable: &str, usual: &str) -> Option<PathBuf> {
    env::var_os(variable)
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| env::home_dir().map(|home| home.join(usual)))
}

/// What a file holds, as [`keep`] wrote it; `None` when there is none.
pub fn read<T: DeserializeOwned>(file: &Path) -> io::Result<Option<T>> {
    match fs::read(file) {
        Ok(kept) => Ok(Some(serde_json::from_slice(&kept)?)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

/// The same; a damaged file is set aside, and holds nothing.
pub fn read_undamaged<T: DeserializeOwned>(file: &Path) -> io::Result<Option<T>> {
    match read(file) {
        Err(error)
            if matches!(
                error.kind(),
                io::ErrorKind::InvalidData | io::ErrorKind::UnexpectedEof
            ) =>
        {
            let aside = aside(file);
            warn!(%error, ?aside, "what was kept cannot be read");
            fs::rename(file, aside)?;
            Ok(None)
        }
        read => read,
    }
}

/// Removes a file, and what was set aside of it.
pub fn discard(file: &Path) -> io::Result<()> {
    remove(file).and(remove(&aside(file)))
}

pub(crate) fn remove(file: &Path) -> io::Result<()> {
    match fs::remove_file(file) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        removed => removed,
    }
}

/// Where a damaged file goes.
pub(crate) fn aside(file: &Path) -> PathBuf {
    file.with_extension("damaged")
}

pub fn keep(file: &Path, content: &impl Serialize) -> io::Result<()> {
    replace(file, &serde_json::to_vec(content)?)
}

/// Replaces a file at once, so that it is never half written. Only its owner
/// reads it.
pub fn replace(file: &Path, mut content: &[u8]) -> io::Result<()> {
    let directory = file.parent().unwrap_or(Path::new("."));
    copy(directory, &mut content)?.persist(file)?;
    Ok(())
}

/// Copies this to a file that goes away unless it takes the place of another.
pub fn copy(directory: &Path, content: &mut dyn Read) -> io::Result<NamedTempFile> {
    fs::create_dir_all(directory)?;
    let mut new = NamedTempFile::new_in(directory)?;
    io::copy(content, &mut new)?;
    new.as_file().sync_all()?;
    Ok(new)
}
