//! Where the application keeps its files.

use std::path::PathBuf;

use hearth_kit::files;
use hearth_kit::jellyfin::Account;
use tracing::warn;

const APPLICATION: &str = "hearth-cinema";

/// Where the files are.
#[derive(Debug, Clone)]
pub struct Directories {
    /// What must last.
    pub state: PathBuf,
    /// What can be read again, from the server or from the drives.
    pub cache: PathBuf,
}

impl Directories {
    /// `None` without a home.
    pub fn of_the_user() -> Option<Self> {
        Some(Self {
            state: files::state(APPLICATION)?,
            cache: files::cache(APPLICATION)?,
        })
    }

    /// The file of the [`Account`](hearth_kit::jellyfin::Account).
    pub fn account(&self) -> PathBuf {
        self.state.join("account.json")
    }

    /// Who watches on which server. One that is lost is linked again.
    pub fn read_account(&self) -> Option<Account> {
        files::read(&self.account()).unwrap_or_else(|error| {
            warn!(%error, "the account is lost");
            None
        })
    }

    /// Whether the downloads may use mobile data.
    pub fn allows_mobile_data(&self) -> bool {
        let kept = files::read(&self.mobile_data());
        let kept = kept.unwrap_or_else(|error| {
            warn!(%error, "the downloads keep off mobile data");
            None
        });
        kept.unwrap_or_default()
    }

    pub fn keep_mobile_data(&self, is_allowed: bool) {
        if let Err(error) = files::keep(&self.mobile_data(), &is_allowed) {
            warn!(%error, "the choice about mobile data is not kept");
        }
    }

    fn mobile_data(&self) -> PathBuf {
        self.state.join("mobile-data.json")
    }

    /// What was copied from the server.
    pub fn downloads(&self) -> PathBuf {
        self.state.join("films")
    }

    /// The pictures of the server.
    pub fn pictures(&self) -> PathBuf {
        self.cache.join("pictures")
    }

    /// The pictures made from the films of the drives.
    pub fn pictures_of_drives(&self) -> PathBuf {
        self.cache.join("drive-pictures")
    }
}
