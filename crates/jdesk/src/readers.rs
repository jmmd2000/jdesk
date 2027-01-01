//! The read-only connections, shared by every client.

use std::sync::{Mutex, PoisonError};
use std::time::Instant;

use jdesk_store::{DataFolder, Reader, StoreError};
use tokio::sync::Semaphore;

use crate::error::HelperError;
use crate::slow::Waits;

const MOST_CONNECTIONS: usize = 4;

/// Runs reads on blocking threads, at most four at a time. A connection is opened when it is first needed.
pub struct Readers {
    folder: DataFolder,
    permits: Semaphore,
    idle: Mutex<Vec<Reader>>,
}

impl Readers {
    pub fn new(folder: DataFolder) -> Readers {
        Readers {
            folder,
            permits: Semaphore::new(MOST_CONNECTIONS),
            idle: Mutex::new(Vec::new()),
        }
    }

    pub async fn read<Answer: Send + 'static>(
        &self,
        read: impl FnOnce(&mut Reader) -> Result<Answer, StoreError> + Send + 'static,
    ) -> Result<Answer, HelperError> {
        let (waits, asked) = (Waits::current(), Instant::now());
        let _permit = self.permits.acquire().await;
        let idle = self.idle().pop();
        let folder = self.folder.clone();
        let (reader, answer) = tokio::task::spawn_blocking(move || {
            if let Some(waits) = waits {
                waits.add_reader(asked.elapsed());
            }
            let mut reader = match idle {
                Some(reader) => reader,
                None => Reader::open(&folder)?,
            };
            let answer = read(&mut reader);
            Ok::<_, StoreError>((reader, answer))
        })
        .await
        .map_err(HelperError::Task)??;
        self.idle().push(reader);
        Ok(answer?)
    }

    fn idle(&self) -> std::sync::MutexGuard<'_, Vec<Reader>> {
        self.idle.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
