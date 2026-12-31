//! File steps the installer and the uninstaller share.

use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use crate::error::HelperError;

/// Writes the file, and makes its folder when that is missing.
pub fn write(file: &Path, text: &str) -> Result<(), HelperError> {
    make_folder_of(file)?;
    fs::write(file, text).map_err(HelperError::io("write", file))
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
