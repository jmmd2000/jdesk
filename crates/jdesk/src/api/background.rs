//! The methods that keep the installed copy running with no window open.

use std::time::Duration;

use jdesk_core::api::{
    BackgroundGetParams, BackgroundReply, BackgroundSetParams, ErrorCode, Method, RequestMessage,
};
use serde_json::Value;

use super::Api;
use super::client::{ApiError, failed, params, result, unknown_method};
use crate::error::HelperError;
use crate::install::background::{Background, read_or_turn};

/// The task has 30 seconds to open its session, and PowerShell needs some before that. A Windows command can also hang.
const LIMIT: Duration = Duration::from_secs(90);

pub async fn call(api: &Api, request: &RequestMessage) -> Result<Value, ApiError> {
    match request.method.as_str() {
        BackgroundGetParams::NAME => {
            let BackgroundGetParams {} = params(request)?;
            let reply = ask(api, request, None).await?;
            result::<BackgroundGetParams>(api, &reply)
        }
        BackgroundSetParams::NAME => {
            let BackgroundSetParams { is_on } = params(request)?;
            let _changing = api.settings.changing.lock().await;
            let reply = ask(api, request, Some(is_on)).await?;
            result::<BackgroundSetParams>(api, &reply)
        }
        other => Err(unknown_method(other)),
    }
}

async fn ask(
    api: &Api,
    request: &RequestMessage,
    is_on: Option<bool>,
) -> Result<BackgroundReply, ApiError> {
    let Some(places) = api.settings.installed.clone() else {
        return Err(unknown_method(&request.method));
    };
    let environment = api.chats.windows_environment();
    let work = tokio::task::spawn_blocking(move || read_or_turn(&places, Some(environment), is_on));
    let Ok(done) = tokio::time::timeout(LIMIT, work).await else {
        return Err(ApiError::new(
            ErrorCode::BackgroundFailed,
            "Windows didn't answer",
        ));
    };
    match done.map_err(|error| failed(api, &HelperError::Task(error)))? {
        Ok(Background::Off) => Ok(BackgroundReply {
            is_on: false,
            problem: None,
        }),
        Ok(Background::On) => Ok(BackgroundReply {
            is_on: true,
            problem: None,
        }),
        Ok(Background::Failing(problem)) => Ok(BackgroundReply {
            is_on: true,
            problem: Some(problem),
        }),
        Err(error) => {
            api.log
                .warn(&format!("could not ask Windows for the task: {error}"));
            Err(ApiError::new(
                ErrorCode::BackgroundFailed,
                error.to_string(),
            ))
        }
    }
}
