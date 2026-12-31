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
