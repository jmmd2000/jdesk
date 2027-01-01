//! The methods for the files that agents make to be looked at.

use std::sync::Arc;

use jdesk_core::api::{
    ArtefactOpenParams, ArtefactOpenReply, ArtefactSaveAnswersParams, ArtefactSetScriptsParams,
    ArtefactsListParams, ChatArtefactsParams, Done, ErrorCode, Method, RequestMessage,
};
use jdesk_core::artefact::{Artefact, ArtefactKind, answers_fit};
use jdesk_core::record::{Patch, Table};
use jdesk_store::StoreError;
use serde_json::{Map, Value, json};

use super::Api;
use super::client::{
    ApiError, USUAL_PAGE, failed, list_place, page_size, params, result, unknown_chat,
};
use crate::error::HelperError;

pub async fn call(api: &Api, request: &RequestMessage) -> Result<Value, ApiError> {
    match request.method.as_str() {
        ChatArtefactsParams::NAME => {
            let ChatArtefactsParams { chat_id } = params(request)?;
            let read = api
                .readers
                .read(move |reader| reader.chat_artefacts(&chat_id));
            let artefacts = read.await.map_err(|error| failed(api, &error))?;
            result::<ChatArtefactsParams>(api, &artefacts.ok_or_else(unknown_chat)?)
        }
        ArtefactsListParams::NAME => {
            let params: ArtefactsListParams = params(request)?;
            let limit = page_size(params.limit, USUAL_PAGE)?;
            let after = list_place(params.after.as_deref())?;
            let read = api
                .readers
                .read(move |reader| reader.artefacts(after.as_ref(), limit));
            let reply = read.await.map_err(|error| failed(api, &error))?;
            result::<ArtefactsListParams>(api, &reply)
        }
        ArtefactOpenParams::NAME => {
            let address = open(api, params(request)?).await?;
            result::<ArtefactOpenParams>(api, &ArtefactOpenReply { address })
        }
        ArtefactSetScriptsParams::NAME => {
            set_scripts(api, params(request)?).await?;
            result::<ArtefactSetScriptsParams>(api, &Done {})
        }
        _ => {
            save_answers(api, params(request)?).await?;
            result::<ArtefactSaveAnswersParams>(api, &Done {})
        }
    }
}

async fn open(api: &Api, params: ArtefactOpenParams) -> Result<String, ApiError> {
    let ArtefactOpenParams {
        artefact_id,
        position,
    } = params;
    let artefact = page(api, &artefact_id).await?;
    let version = api
        .readers
        .read(move |reader| reader.artefact_version(&artefact_id, position))
        .await
        .map_err(|error| failed(api, &error))?
        .ok_or_else(unknown_artefact)?;

    let contents = Arc::clone(&api.contents);
    let hash = version.content_hash.clone();
    let is_there = tokio::task::spawn_blocking(move || contents.read(&hash).map(|_| ()))
        .await
        .map_err(|error| failed(api, &HelperError::Task(error)))?;
    match is_there {
        Ok(()) => {}
        Err(StoreError::ContentMissing(_)) => {
            let text = "the content of this version is gone";
            return Err(ApiError::new(ErrorCode::ContentMissing, text));
        }
        Err(error) => return Err(failed(api, &error.into())),
    }
    api.pages
        .offer(version.content_hash, artefact.scripts_allowed)
        .map_err(|error| failed(api, &error))
}

async fn set_scripts(api: &Api, params: ArtefactSetScriptsParams) -> Result<(), ApiError> {
    let artefact = page(api, &params.artefact_id).await?;
    let fields = Map::from_iter([("scripts_allowed".to_string(), json!(params.allowed))]);
    write(api, artefact, fields).await
}

async fn save_answers(api: &Api, params: ArtefactSaveAnswersParams) -> Result<(), ApiError> {
    let given = [
        ("answers", params.answers),
        ("sent_answers", params.sent_answers),
    ];
    let mut fields = Map::new();
    for (column, answers) in given {
        let Some(answers) = answers else {
            continue;
        };
        if !answers_fit(&answers) {
            let text = "there are too many answers, or they are too long";
            return Err(ApiError::new(ErrorCode::BadParams, text));
        }
        fields.insert(column.to_string(), json!(answers));
    }
    let artefact = page(api, &params.artefact_id).await?;
    write(api, artefact, fields).await
}

async fn write(api: &Api, artefact: Artefact, fields: Map<String, Value>) -> Result<(), ApiError> {
    let row = Patch {
        table: Table::Artefact,
        id: artefact.id,
        fields,
    };
    let written = api.writer.write(vec![row]).await;
    written.map(|_| ()).map_err(|error| failed(api, &error))
}

/// The artefact with this ID, which must be an HTML page. No other kind is shown by the second port.
async fn page(api: &Api, id: &str) -> Result<Artefact, ApiError> {
    let id = id.to_string();
    let artefact = api
        .readers
        .read(move |reader| reader.artefact(&id))
        .await
        .map_err(|error| failed(api, &error))?
        .ok_or_else(unknown_artefact)?;
    if artefact.kind != ArtefactKind::Html {
        let text = "only an HTML artefact is a page";
        return Err(ApiError::new(ErrorCode::BadParams, text));
    }
    Ok(artefact)
}

fn unknown_artefact() -> ApiError {
    ApiError::new(ErrorCode::UnknownArtefact, "there is no such artefact")
}
