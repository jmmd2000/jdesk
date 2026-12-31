use std::fs::{File, OpenOptions, TryLockError};
use std::path::Path;

use crate::error::HelperError;

/// Proof that this process is the only helper on a data folder. The lock goes when this is dropped or the process ends.
pub struct InstanceLock {
    _file: File,
}

impl InstanceLock {
    pub fn take(path: &Path) -> Result<InstanceLock, HelperError> {
        let file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(path)
            .map_err(HelperError::io("open", path))?;
        match file.try_lock() {
            Ok(()) => Ok(InstanceLock { _file: file }),
            Err(TryLockError::WouldBlock) => Err(HelperError::AlreadyRunning(path.to_path_buf())),
            Err(TryLockError::Error(source)) => Err(HelperError::io("lock", path)(source)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_lock_on_one_file_is_refused_until_the_first_goes() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("helper.lock");

        let first = InstanceLock::take(&path).unwrap();
        assert!(matches!(
            InstanceLock::take(&path),
            Err(HelperError::AlreadyRunning(_))
        ));

        drop(first);
        assert!(InstanceLock::take(&path).is_ok());
    }
}
