//! The methods of what the user has chosen for every window.

use std::sync::Arc;

use jdesk_core::api::{
    BackupAccessParams, BackupAccessReply, BackupRunParams, BackupSetFolderParams,
    BackupSetFolderReply, Done, ErrorCode, HelperEvent, Method, RequestMessage, SettingsGetParams,
    SettingsGetReply, SettingsSetParams,
};
use serde_json::Value;
use tokio::sync::Mutex;

use super::Api;
use super::client::{ApiError, failed, params, result, unknown_method};
use crate::backup_access::Access;
use crate::backup_folder::FolderRefusal;
use crate::backups::Backups;
use crate::config::BACKUP_VARIABLE;
use crate::install::Places;
use crate::limits::FixedLimits;

/// What the methods need beside the database.
pub struct SettingsPlace {
    pub limits: FixedLimits,
    pub backups: Arc<Backups>,
    /// Where the installed copy is. `None` for a helper that no install has put in place.
    pub installed: Option<Places>,
    /// Held from the write until the chats have the new limits, so that two saves can't mix.
    pub changing: Mutex<()>,
}

pub async fn call(api: &Api, request: &RequestMessage) -> Result<Value, ApiError> {
    match request.method.as_str() {
        SettingsGetParams::NAME => {
            let SettingsGetParams {} = params(request)?;
            let reply = read(api).await?;
            result::<SettingsGetParams>(api, &reply)
        }
        SettingsSetParams::NAME => {
            let SettingsSetParams { settings } = params(request)?;
            settings
                .check()
                .map_err(|error| ApiError::new(ErrorCode::BadParams, error.to_string()))?;
            let place = &api.settings;
            let _changing = place.changing.lock().await;
            let saved = api.writer.save_settings(settings.clone()).await;
            saved.map_err(|error| failed(api, &error))?;
            let idle = place.limits.idle(&settings);
            api.chats
                .set_limits(idle, place.limits.live_limit(&settings));
            api.chats.read_older_chats(settings.reads_older_chats());
            api.windows.choose(settings);
            tokio::spawn(api.windows.clone().match_registration());
            api.writer.tell(HelperEvent::SettingsChanged);
            result::<SettingsSetParams>(api, &Done {})
        }
        BackupSetFolderParams::NAME => {
            let BackupSetFolderParams { folder } = params(request)?;
            let backups = &api.settings.backups;
            let refused = |reason: String| ApiError::new(ErrorCode::BackupFolderRefused, reason);
            if backups.is_fixed() {
                return Err(refused(format!("{BACKUP_VARIABLE} sets the folder")));
            }
            let _changing = api.settings.changing.lock().await;
            let environment = api.chats.windows_environment();
            let old = match backups.choose(folder, environment, false).await {
                Ok(old) => old,
                Err(FolderRefusal::Helper(error)) => return Err(failed(api, &error)),
                Err(error) => return Err(refused(error.to_string())),
            };
            let old_folder = old.map(|folder| folder.display().to_string());
            result::<BackupSetFolderParams>(api, &BackupSetFolderReply { old_folder })
        }
        BackupRunParams::NAME => {
            let BackupRunParams {} = params(request)?;
            api.settings.backups.ask();
            result::<BackupRunParams>(api, &Done {})
        }
        BackupAccessParams::NAME => {
            let BackupAccessParams {} = params(request)?;
            let environment = api.chats.windows_environment();
            let access = api.settings.backups.access(&environment).await;
            let others = match access.map_err(|error| failed(api, &error))? {
                Access::OwnerOnly => Some(Vec::new()),
                Access::Others(others) => Some(others),
                Access::Unknown => None,
            };
            result::<BackupAccessParams>(api, &BackupAccessReply { others })
        }
        other => Err(unknown_method(other)),
    }
}

async fn read(api: &Api) -> Result<SettingsGetReply, ApiError> {
    let SettingsPlace {
        limits, backups, ..
    } = &api.settings;
    let backups = backups.clone();
    let read = api
        .readers
        .read(move |reader| Ok((reader.settings()?, backups.state(reader)?)));
    let (settings, backup) = read.await.map_err(|error| failed(api, &error))?;
    let older_chats = api.chats.older_chats().await;
    Ok(SettingsGetReply {
        older_chats: older_chats.map_err(|error| failed(api, &error))?,
        idle_minutes: limits.idle_shown(&settings),
        live_limit: limits.live_limit_shown(&settings),
        settings,
        backup,
    })
}
