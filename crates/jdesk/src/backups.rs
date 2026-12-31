//! Where the daily backup goes, and whether one runs now.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use jdesk_core::api::{BackupState, HelperEvent};
use jdesk_store::{DataFolder, MetaKey, Reader, StoreError, free_bytes};

use crate::backup_access::{self, Access};
use crate::backup_folder::{self, DRIVES, FolderRefusal, Place};
use crate::config::BACKUP_VARIABLE;
use crate::error::HelperError;
use crate::readers::Readers;
use crate::windows::Scripts;
use crate::writer::Writer;

/// How long the check of a folder may take. A Windows command can hang.
const CHECK_LIMIT: Duration = Duration::from_secs(60);

pub struct Backups {
    data: DataFolder,
    /// The folder that the environment sets. It wins over the one that the user chose.
    fixed: Option<PathBuf>,
    readers: std::sync::Arc<Readers>,
    writer: Writer,
    now: Mutex<Now>,
}

#[derive(Default)]
struct Now {
    /// The user has asked for a backup that has not started yet.
    is_asked: bool,
    is_running: bool,
    /// Why the last one failed, since the helper started.
    problem: Option<String>,
}

impl Backups {
    pub fn new(
        data: DataFolder,
        fixed: Option<PathBuf>,
        readers: std::sync::Arc<Readers>,
        writer: Writer,
    ) -> Backups {
        Backups {
            data,
            fixed,
            readers,
            writer,
            now: Mutex::default(),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Now> {
        self.now.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The folder that counts now.
    pub fn folder(&self, reader: &Reader) -> Result<PathBuf, StoreError> {
        if let Some(fixed) = &self.fixed {
            return Ok(fixed.clone());
        }
        let chosen = reader.backup_folder()?;
        Ok(chosen.unwrap_or_else(|| self.data.backups().join("daily")))
    }

    /// False when it is inside the data folder, where one disk failure takes both.
    pub fn is_elsewhere(&self, folder: &Path) -> bool {
        !folder.starts_with(self.data.root())
    }

    /// Whether a backup can go there. The one inside the data folder is made when it is needed. No other one is, because
    /// a folder that is missing can mean a drive that is gone, and the backup would go to another disk.
    pub fn is_there(&self, folder: &Path) -> bool {
        !self.is_elsewhere(folder)
            || (folder.is_dir()
                && backup_folder::missing_drive(folder, Path::new(DRIVES)).is_none())
    }

    pub fn state(&self, reader: &Reader) -> Result<BackupState, StoreError> {
        let folder = self.folder(reader)?;
        let is_there = self.is_there(&folder);
        let space = if is_there {
            free_bytes(&folder).ok()
        } else {
            None
        };
        let bytes = if is_there {
            reader.backup_bytes(&folder)?
        } else {
            0
        };
        let failed_at = reader.meta_time(MetaKey::LastBackupFailedAt)?;
        let now = self.lock();
        Ok(BackupState {
            is_elsewhere: self.is_elsewhere(&folder),
            folder: folder.display().to_string(),
            variable: self.fixed.as_ref().map(|_| BACKUP_VARIABLE),
            is_there,
            bytes,
            free_bytes: space,
            last_at: reader.meta_time(MetaKey::LastBackupAt)?,
            is_running: now.is_asked || now.is_running,
            problem: now.problem.clone().filter(|_| failed_at.is_some()),
            failed_at,
        })
    }

    /// Has a backup made as soon as the upkeep is free.
    pub fn ask(&self) {
        self.lock().is_asked = true;
        self.writer.tell(HelperEvent::SettingsChanged);
    }

    pub fn is_asked(&self) -> bool {
        self.lock().is_asked
    }

    /// Takes what the user has asked for. `true` means that a backup is to be made whatever the day.
    pub fn take_asked(&self) -> bool {
        let mut now = self.lock();
        let is_asked = std::mem::take(&mut now.is_asked);
        // It shows as running without a gap.
        now.is_running = is_asked;
        is_asked
    }

    pub fn start(&self) {
        self.lock().is_running = true;
        self.writer.tell(HelperEvent::SettingsChanged);
    }

    pub fn finish(&self, problem: Option<String>) {
        {
            let mut now = self.lock();
            now.is_running = false;
            now.problem = problem;
        }
        self.writer.tell(HelperEvent::SettingsChanged);
    }

    /// Checks the folder, makes it when it has to be and has the next backup go there. `None` is the one inside the data
    /// folder. `environment` is what a Windows program is started with. Gives the old folder when it is another one.
    pub async fn choose(
        &self,
        text: Option<String>,
        environment: HashMap<String, String>,
        is_made: bool,
    ) -> Result<Option<PathBuf>, FolderRefusal> {
        let old = self.current().await?;
        let folder = match text {
            Some(text) => Some(self.prepare(text, environment, is_made).await?),
            None => None,
        };
        self.writer.set_backup_folder(folder).await?;
        self.writer.tell(HelperEvent::SettingsChanged);
        let new = self.current().await?;
        Ok((old != new).then_some(old))
    }

    async fn prepare(
        &self,
        text: String,
        environment: HashMap<String, String>,
        is_made: bool,
    ) -> Result<PathBuf, FolderRefusal> {
        let data = self.data.root().to_path_buf();
        let check = tokio::task::spawn_blocking(move || {
            let scripts = Scripts::write_to(data.join("windows"))?.with_environment(environment);
            let place = Place {
                data: &data,
                scripts: &scripts,
                is_made,
            };
            backup_folder::prepare(&text, &place)
        });
        match tokio::time::timeout(CHECK_LIMIT, check).await {
            Ok(checked) => checked.map_err(HelperError::Task)?,
            Err(_) => Err(FolderRefusal::NotMade("Windows didn't answer".to_string())),
        }
    }

    async fn current(&self) -> Result<PathBuf, HelperError> {
        if let Some(fixed) = &self.fixed {
            return Ok(fixed.clone());
        }
        let chosen = self.readers.read(|reader| reader.backup_folder()).await?;
        Ok(chosen.unwrap_or_else(|| self.data.backups().join("daily")))
    }

    pub fn is_fixed(&self) -> bool {
        self.fixed.is_some()
    }

    /// Who else can open the folder.
    pub async fn access(
        &self,
        environment: &HashMap<String, String>,
    ) -> Result<Access, HelperError> {
        let folder = self.current().await?;
        Ok(backup_access::read(&folder, environment).await)
    }
}
