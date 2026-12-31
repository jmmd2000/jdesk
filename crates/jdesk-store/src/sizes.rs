//! How much room things take, for `jdesk status`.

use std::fs;
use std::path::Path;

use crate::StoreError;

/// The total size of the files under `path`. A missing folder counts as empty.
pub fn folder_bytes(path: &Path) -> Result<u64, StoreError> {
    if !path.exists() {
        return Ok(0);
    }
    let mut total = 0;
    for entry in fs::read_dir(path).map_err(StoreError::io("list", path))? {
        let entry = entry.map_err(StoreError::io("list", path))?;
        let metadata = entry
            .metadata()
            .map_err(StoreError::io("read the size of", &entry.path()))?;
        if metadata.is_dir() {
            total += folder_bytes(&entry.path())?;
        } else {
            total += metadata.len();
        }
    }
    Ok(total)
}

/// The free space, in bytes, on the disk that holds `path`.
pub fn free_bytes(path: &Path) -> Result<u64, StoreError> {
    let disk = rustix::fs::statvfs(path)
        .map_err(|error| StoreError::io("read the free space of", path)(error.into()))?;
    Ok(disk.f_bavail * disk.f_frsize)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adds_up_files_in_nested_folders() {
        let directory = tempfile::tempdir().unwrap();
        fs::create_dir_all(directory.path().join("a/b")).unwrap();
        fs::write(directory.path().join("one"), [0u8; 100]).unwrap();
        fs::write(directory.path().join("a/b/two"), [0u8; 250]).unwrap();

        assert_eq!(folder_bytes(directory.path()).unwrap(), 350);
        assert_eq!(folder_bytes(&directory.path().join("missing")).unwrap(), 0);
    }

    #[test]
    fn reports_free_space() {
        let directory = tempfile::tempdir().unwrap();
        assert!(free_bytes(directory.path()).unwrap() > 0);
    }
}
