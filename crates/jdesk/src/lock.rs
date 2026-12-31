use std::fs::{File, OpenOptions, TryLockError};
use std::path::Path;

use crate::error::HelperError;

/// Proof that this process is the only helper on a data folder. The lock goes when this is dropped or the process ends.
pub struct InstanceLock {
    file: File,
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
            Ok(()) => Ok(InstanceLock { file }),
            Err(TryLockError::WouldBlock) => Err(HelperError::AlreadyRunning(path.to_path_buf())),
            Err(TryLockError::Error(source)) => Err(HelperError::io("lock", path)(source)),
        }
    }
}

impl Drop for InstanceLock {
    /// Closing the file is not enough. A process that is being started has a copy of it for a moment, and the lock
    /// stays until every copy is closed.
    fn drop(&mut self) {
        // It fails only for a file that can't be locked, and this one was.
        let _ = self.file.unlock();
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

    #[test]
    fn a_lock_goes_while_another_process_has_a_copy_of_its_file() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("helper.lock");
        let first = InstanceLock::take(&path).unwrap();
        let copy = first.file.try_clone().unwrap();
        drop(first);
        assert!(InstanceLock::take(&path).is_ok());
        drop(copy);
    }
}
