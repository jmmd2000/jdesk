//! File steps the installer and the uninstaller share.

use std::fs;
use std::io::{ErrorKind, Write};
use std::path::Path;

use crate::error::HelperError;

/// Writes the file, and makes its folder when that is missing.
pub fn write(file: &Path, text: &str) -> Result<(), HelperError> {
    make_folder_of(file)?;
    fs::write(file, text).map_err(HelperError::io("write", file))
}

/// Puts a new file in the old one's place in one step, so a crash or a power cut leaves the old text or the new.
pub fn replace(file: &Path, text: &str) -> Result<(), HelperError> {
    make_folder_of(file)?;
    // A rename onto a link would replace the link, not the file it leads to.
    let file = fs::canonicalize(file).unwrap_or_else(|_| file.to_path_buf());
    let partial = file.with_extension("partial");
    fs::File::create(&partial)
        .and_then(|mut handle| {
            handle.write_all(text.as_bytes())?;
            handle.sync_all()
        })
        .map_err(HelperError::io("write", &partial))?;
    fs::rename(&partial, &file).map_err(HelperError::io("rename", &partial))
}

pub fn make_folder_of(file: &Path) -> Result<(), HelperError> {
    match file.parent() {
        Some(folder) => fs::create_dir_all(folder).map_err(HelperError::io("create", folder)),
        None => Ok(()),
    }
}

pub fn read_if_present(file: &Path) -> Result<Option<String>, HelperError> {
    match fs::read_to_string(file) {
        Ok(text) => Ok(Some(text)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(HelperError::io("read", file)(error)),
    }
}

pub fn remove_if_present(file: &Path) -> Result<(), HelperError> {
    match fs::remove_file(file) {
        Err(error) if error.kind() != ErrorKind::NotFound => {
            Err(HelperError::io("delete", file)(error))
        }
        _ => Ok(()),
    }
}

pub fn rename_if_present(from: &Path, to: &Path) -> Result<(), HelperError> {
    match fs::rename(from, to) {
        Err(error) if error.kind() != ErrorKind::NotFound => {
            Err(HelperError::io("rename", from)(error))
        }
        _ => Ok(()),
    }
}

pub fn remove_folder_if_present(folder: &Path) -> Result<(), HelperError> {
    match fs::remove_dir_all(folder) {
        Err(error) if error.kind() != ErrorKind::NotFound => {
            Err(HelperError::io("delete", folder)(error))
        }
        _ => Ok(()),
    }
}

/// Copies the files and folders in `from` into a new folder at `to`.
pub fn copy_folder(from: &Path, to: &Path) -> Result<(), HelperError> {
    fs::create_dir_all(to).map_err(HelperError::io("create", to))?;
    for entry in fs::read_dir(from).map_err(HelperError::io("list", from))? {
        let source = entry.map_err(HelperError::io("list", from))?.path();
        let target = to.join(source.file_name().unwrap_or_default());
        if source.is_dir() {
            copy_folder(&source, &target)?;
        } else {
            fs::copy(&source, &target).map_err(HelperError::io("copy to", &target))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replaces_the_file_behind_a_link_and_leaves_nothing_else() {
        let directory = tempfile::tempdir().unwrap();
        let file = directory.path().join("real.conf");
        let link = directory.path().join("link.conf");
        fs::write(&file, "old").unwrap();
        std::os::unix::fs::symlink(&file, &link).unwrap();

        replace(&link, "new").unwrap();

        assert!(link.is_symlink());
        assert_eq!(fs::read_to_string(&file).unwrap(), "new");
        assert_eq!(fs::read_dir(directory.path()).unwrap().count(), 2);
    }
}
