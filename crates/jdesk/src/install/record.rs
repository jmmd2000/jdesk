//! What the installer changed on the PC, kept so the uninstaller reverses only that.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::files;
use super::wsl_config::Change;
use crate::error::HelperError;

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Record {
    /// False from the moment the program is replaced until the new helper answers.
    pub last_start_worked: bool,
    /// True when linger was off before the install.
    pub linger_turned_on: bool,
    /// True when an older installer wrote `JDESK_BACKUP`.
    pub backup_set: bool,
    /// The edit that an older install made to `.wslconfig`.
    pub wsl_config: Option<WslConfigEdit>,
    /// Whether the start task was set up. A record without it is of an older install, which always did that.
    #[serde(default = "always")]
    pub in_background: bool,
    /// The distro that the start task starts.
    pub distribution: Option<String>,
}

fn always() -> bool {
    true
}

#[derive(Debug, Serialize, Deserialize)]
pub struct WslConfigEdit {
    pub file: PathBuf,
    /// The copy from before the first edit. `None` when there was no file.
    pub copy: Option<PathBuf>,
    pub change: Change,
}

impl Record {
    /// Reads the record. `None` when nothing is installed.
    pub fn load(file: &Path) -> Result<Option<Record>, HelperError> {
        let Some(text) = files::read_if_present(file)? else {
            return Ok(None);
        };
        serde_json::from_str(&text)
            .map(Some)
            .map_err(|error| HelperError::io("understand", file)(error.into()))
    }

    pub fn save(&self, file: &Path) -> Result<(), HelperError> {
        let text = serde_json::to_string_pretty(self)
            .map_err(|error| HelperError::io("write", file)(error.into()))?;
        files::replace(file, &text)
    }
}
