//! Checks a folder that the user names for the daily backup, and makes it.

use std::ffi::OsStr;
use std::fs::{self, DirBuilder, OpenOptions};
use std::io;
use std::os::unix::fs::{DirBuilderExt, MetadataExt};
use std::path::{Component, Path, PathBuf};

use crate::error::HelperError;
use crate::windows::{self, Scripts};

/// Where WSL puts the Windows drives.
pub const DRIVES: &str = "/mnt";
/// The file that shows whether the folder can be written in. It is deleted at once.
const TRIAL_FILE: &str = "jdesk-can-write";

/// Why a folder can't take the backups. Nothing was saved.
#[derive(Debug, thiserror::Error)]
pub enum FolderRefusal {
    #[error(r"Give the full path of a folder, such as /mnt/d/jdesk or D:\jdesk")]
    NotAPath,
    #[error("The drive {0} isn't there")]
    NoDrive(String),
    #[error("Name a folder on the drive, not the whole drive")]
    WholeDrive,
    #[error("It is inside jdesk's own data folder")]
    InsideData,
    #[error("It is a file")]
    IsFile,
    #[error("It holds other files. Name a new folder or an empty one")]
    HoldsOthers,
    #[error("It can't be made: {0}")]
    NotMade(String),
    #[error("jdesk can't write in it: {0}")]
    NotWritable(io::Error),
    #[error(transparent)]
    Helper(#[from] HelperError),
}

/// What the check needs to know of this PC.
pub struct Place<'a> {
    pub data: &'a Path,
    pub scripts: &'a Scripts,
    /// The folder is there with the right permissions, because the installer has made it.
    pub is_made: bool,
}

/// Checks the folder, makes it when it isn't there and gives its Linux path. On a Windows drive only the user's own
/// Windows account can open it from then on.
pub fn prepare(text: &str, place: &Place<'_>) -> Result<PathBuf, FolderRefusal> {
    let folder = match read_path(text)? {
        Written::Linux(path) => path,
        Written::Windows(path) => {
            windows::linux_path(&path).map_err(|_| FolderRefusal::NoDrive(path[..2].to_string()))?
        }
    };
    if let Some(drive) = missing_drive(&folder, Path::new(DRIVES)) {
        return Err(FolderRefusal::NoDrive(drive));
    }
    let there = nearest_there(&folder);
    let resolved = there
        .canonicalize()
        .map_err(HelperError::io("find", there))?;
    let data = place.data.canonicalize();
    let data = data.map_err(HelperError::io("find", place.data))?;
    if resolved.starts_with(&data) {
        return Err(FolderRefusal::InsideData);
    }
    if folder.exists() {
        if !folder.is_dir() {
            return Err(FolderRefusal::IsFile);
        }
        if !windows::holds_only_backups(&folder)? {
            return Err(FolderRefusal::HoldsOthers);
        }
    }
    if !place.is_made {
        make(&folder, place.scripts)?;
    }
    try_to_write(&folder).map_err(FolderRefusal::NotWritable)?;
    Ok(folder)
}

fn make(folder: &Path, scripts: &Scripts) -> Result<(), FolderRefusal> {
    if !windows::has_windows_drives() {
        return make_in_linux(folder);
    }
    let windows_path = windows::windows_path(folder)?;
    if !windows::is_on_a_drive(&windows_path) {
        return make_in_linux(folder);
    }
    // A drive ends with a backslash, and a folder on it does not.
    if windows_path.ends_with('\\') {
        return Err(FolderRefusal::WholeDrive);
    }
    let made = scripts.create_backup_folder(&windows_path);
    made.map_err(|error| FolderRefusal::NotMade(error.to_string()))
}

fn make_in_linux(folder: &Path) -> Result<(), FolderRefusal> {
    let mut builder = DirBuilder::new();
    let made = builder.recursive(true).mode(0o700).create(folder);
    made.map_err(|error| FolderRefusal::NotMade(error.to_string()))
}

fn try_to_write(folder: &Path) -> io::Result<()> {
    let file = folder.join(TRIAL_FILE);
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&file)?;
    fs::remove_file(&file)
}

/// The folder itself, or the nearest one above it that is there.
fn nearest_there(folder: &Path) -> &Path {
    let there = folder.ancestors().find(|path| path.exists());
    there.unwrap_or(Path::new("/"))
}

#[derive(Debug, PartialEq, Eq)]
enum Written {
    Linux(PathBuf),
    /// With backslashes, and none at the end.
    Windows(String),
}

/// Tells a Linux path from a Windows one.
fn read_path(text: &str) -> Result<Written, FolderRefusal> {
    let text = text.trim();
    if text.starts_with('/') {
        let path = Path::new(text);
        let goes_up = path.components().any(|part| part == Component::ParentDir);
        if goes_up || text.contains(char::is_control) {
            return Err(FolderRefusal::NotAPath);
        }
        let path: PathBuf = path.components().collect();
        return Ok(Written::Linux(path));
    }
    let path = text.replace('/', "\\");
    let path = path.trim_end_matches('\\');
    if windows::is_folder_on_a_drive(path) {
        return Ok(Written::Windows(path.to_string()));
    }
    let is_drive = path.len() == 2 && path.ends_with(':');
    Err(if is_drive {
        FolderRefusal::WholeDrive
    } else {
        FolderRefusal::NotAPath
    })
}

/// The drive that a path is on, such as `D:`, when it is not there. WSL can leave an empty folder in its place, on its own
/// disk, and a backup would then go there without a word. `drives` is the folder with the drives.
pub fn missing_drive(folder: &Path, drives: &Path) -> Option<String> {
    let first = folder.strip_prefix(drives).ok()?.components().next()?;
    let letter = first.as_os_str();
    if letter.len() != 1 {
        return None;
    }
    let device = |path: &Path| path.metadata().map(|metadata| metadata.dev()).ok();
    let mounted = device(&drives.join(letter)).filter(|found| Some(*found) != device(drives));
    mounted.is_none().then(|| name_of_drive(letter))
}

fn name_of_drive(letter: &OsStr) -> String {
    format!("{}:", letter.to_string_lossy().to_uppercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn refusal(text: &str) -> String {
        read_path(text).unwrap_err().to_string()
    }

    #[test]
    fn a_path_is_read_in_the_way_of_linux_or_of_windows() {
        for (text, expected) in [
            (
                "/mnt/d/jdesk backup/",
                Written::Linux("/mnt/d/jdesk backup".into()),
            ),
            (" /srv//copies ", Written::Linux("/srv/copies".into())),
            (
                r"D:\jdesk backup\",
                Written::Windows(r"D:\jdesk backup".to_string()),
            ),
            (
                "d:/copies/jdesk",
                Written::Windows(r"d:\copies\jdesk".to_string()),
            ),
        ] {
            assert_eq!(read_path(text).unwrap(), expected);
        }
    }

    #[test]
    fn a_path_that_names_no_folder_is_refused() {
        let not_a_path = FolderRefusal::NotAPath.to_string();
        for text in [
            "",
            "backups",
            "~/backups",
            "/srv/../etc",
            r"\\server\share",
            r"D:\a\..\b",
            "D:jdesk",
        ] {
            assert_eq!(refusal(text), not_a_path, "{text}");
        }
        for text in ["D:", r"D:\", "d:/"] {
            assert_eq!(refusal(text), FolderRefusal::WholeDrive.to_string());
        }
    }

    #[test]
    fn a_drive_whose_folder_is_empty_or_gone_is_missing() {
        let drives = tempfile::tempdir().unwrap();
        let drives = drives.path();
        fs::create_dir(drives.join("d")).unwrap();
        let missing = |path: &str| missing_drive(&drives.join(path), drives);
        assert_eq!(missing("d/jdesk").as_deref(), Some("D:"));
        assert_eq!(missing("e/jdesk").as_deref(), Some("E:"));
        assert_eq!(missing("wsl/jdesk"), None);
        assert_eq!(missing_drive(Path::new("/srv/d"), drives), None);
    }
}
