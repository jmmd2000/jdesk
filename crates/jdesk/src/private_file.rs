//! Files that only their owner can read.

use std::fs;
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

use crate::error::HelperError;

/// Writes the file under another name first, so nobody ever reads half of it. The text is on the disk before
/// the rename, so a power cut leaves the old file or the new one.
pub fn write(file: &Path, text: &str) -> Result<(), HelperError> {
    let partial = file.with_extension("partial");
    fs::OpenOptions::new()
        .create(true)
        .truncate(true)
        .write(true)
        .mode(0o600)
        .open(&partial)
        .and_then(|mut handle| {
            handle.write_all(text.as_bytes())?;
            handle.sync_all()
        })
        .map_err(HelperError::io("write", &partial))?;
    fs::rename(&partial, file).map_err(HelperError::io("rename", &partial))
}
