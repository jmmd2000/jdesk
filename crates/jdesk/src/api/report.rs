//! What `jdesk status` prints and what a report says of the helper that runs.

use jdesk_core::page_log::PageSource;

use super::{Api, address};
use crate::error::HelperError;
use crate::log_words::LogWords;
use crate::report::{Parts, write};
use crate::status::{Found, Status};

impl Api {
    pub async fn status(&self) -> Result<Status, HelperError> {
        let address = address(self.port);
        let folder = self.folder.clone();
        let backups = self.settings.backups.clone();
        let found = Found {
            programs: self.chats.programs().await,
            adapters: self.adapters.clone(),
            alerts_problem: self.windows.alerts_problem(),
            automatic_starts: self.chats.automatic_starts(),
        };
        let awake = self.chats.awake();
        self.readers
            .read(move |reader| Status::gather(reader, address, &folder, &backups, found, awake))
            .await
    }

    /// `source` is the page that asked.
    pub async fn report(&self, source: Option<PageSource>) -> String {
        let read_settings = self.readers.read(|reader| reader.settings());
        let (status, settings, windows) =
            tokio::join!(self.status(), read_settings, self.windows.about());
        let data = self.folder.root();
        let parts = Parts {
            source,
            status: status.map_err(|error| error.log_words(data)),
            settings: settings.ok(),
            windows,
        };
        write(parts, data)
    }
}
