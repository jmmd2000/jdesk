//! The methods of what the user has chosen for every window.

use std::path::{Path, PathBuf};

use jdesk_core::api::{
    BackupState, Done, ErrorCode, HelperEvent, Method, RequestMessage, SettingsGetParams,
    SettingsGetReply, SettingsSetParams,
};
use jdesk_store::{DataFolder, MetaKey, Reader, StoreError, free_bytes};
use serde_json::Value;
use tokio::sync::Mutex;

use super::Api;
use super::client::{ApiError, failed, params, result, unknown_method};
use crate::limits::FixedLimits;

/// What the methods need beside the database.
pub struct SettingsPlace {
    pub limits: FixedLimits,
    pub folder: DataFolder,
    pub backup_folder: PathBuf,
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
            api.writer.tell(HelperEvent::SettingsChanged);
            result::<SettingsSetParams>(api, &Done {})
        }
        other => Err(unknown_method(other)),
    }
}

async fn read(api: &Api) -> Result<SettingsGetReply, ApiError> {
    let SettingsPlace {
        limits,
        folder,
        backup_folder,
        ..
    } = &api.settings;
    let (folder, backup_folder) = (folder.clone(), backup_folder.clone());
    let read = api.readers.read(move |reader| {
        let backup = backup_state(reader, &folder, &backup_folder)?;
        Ok((reader.settings()?, backup))
    });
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

fn backup_state(
    reader: &Reader,
    folder: &DataFolder,
    backup_folder: &Path,
) -> Result<BackupState, StoreError> {
    Ok(BackupState {
        folder: backup_folder.display().to_string(),
        is_elsewhere: !backup_folder.starts_with(folder.root()),
        free_bytes: free_bytes(backup_folder).ok(),
        last_at: reader.meta_time(MetaKey::LastBackupAt)?,
        failed_at: reader.meta_time(MetaKey::LastBackupFailedAt)?,
    })
}
