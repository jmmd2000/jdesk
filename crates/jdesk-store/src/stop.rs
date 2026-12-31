use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use rusqlite::Connection;

use crate::StoreError;

/// How long another connection gets to write between two steps.
const PAUSE: Duration = Duration::from_millis(5);
/// How many of SQLite's own small steps a query takes between two looks at the sign.
const QUERY_STEPS: i32 = 10_000;
const PIECE_BYTES: usize = 1024 * 1024;

/// Asks slow work to stop. Every clone is the same sign.
#[derive(Debug, Clone, Default)]
pub struct StopSign {
    is_given: Arc<AtomicBool>,
}

impl StopSign {
    pub fn give(&self) {
        self.is_given.store(true, Ordering::Relaxed);
    }

    pub fn is_given(&self) -> bool {
        self.is_given.load(Ordering::Relaxed)
    }

    fn check(&self) -> Result<(), StoreError> {
        if self.is_given() {
            return Err(StoreError::Stopped);
        }
        Ok(())
    }

    /// For the time between two steps of slow work, with no lock held. Fails once the sign is given.
    pub(crate) fn pause(&self) -> Result<(), StoreError> {
        self.check()?;
        thread::sleep(PAUSE);
        Ok(())
    }

    /// Makes every query on the connection fail once the sign is given, also one that is under way.
    pub(crate) fn watch(&self, connection: &mut Connection) -> Result<(), StoreError> {
        let sign = self.clone();
        connection.progress_handler(QUERY_STEPS, Some(move || sign.is_given()))?;
        Ok(())
    }

    /// Copies a file and saves the copy to disk. A copy that stops half way stays as it is.
    pub(crate) fn copy_file(&self, from: &mut File, to: &Path) -> Result<(), StoreError> {
        let mut copy = OpenOptions::new()
            .create(true)
            .truncate(true)
            .write(true)
            .mode(0o600)
            .open(to)
            .map_err(StoreError::io("copy to", to))?;
        let mut piece = vec![0; PIECE_BYTES];
        loop {
            self.check()?;
            let count = from
                .read(&mut piece)
                .map_err(StoreError::io("read what goes to", to))?;
            if count == 0 {
                return copy.sync_all().map_err(StoreError::io("save", to));
            }
            copy.write_all(&piece[..count])
                .map_err(StoreError::io("copy to", to))?;
        }
    }
}
