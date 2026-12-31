//! The methods of the user's MCP servers, both those of jdesk's own list and those of the agents, and of their images. No reply has a secret in it.

use std::sync::Arc;

use jdesk_core::api::{
    Done, ErrorCode, Method, RequestMessage, ServersFoundParams, ServersFoundReply,
    ServersImagesParams, ServersImagesReply, ServersListParams, ServersListReply,
    ServersRemoveParams, ServersSaveParams, ServersSetImageParams, ServersShareParams,
};
use jdesk_core::attachment::check_server_image;
use jdesk_store::StoreError;
use serde_json::Value;

use super::Api;
use super::client::{ApiError, failed, params, result, unknown_method};
use crate::error::HelperError;
use crate::servers::SaveError;

/// The most bytes of a name that can have an image.
const LONGEST_NAME: usize = 256;

pub async fn call(api: &Api, request: &RequestMessage) -> Result<Value, ApiError> {
    match request.method.as_str() {
        ServersListParams::NAME => {
            let ServersListParams {} = params(request)?;
            let list = api.servers.list().await;
            let list = list.map_err(|error| failed(api, &error))?;
            let servers = list.iter().map(|server| server.for_client()).collect();
            result::<ServersListParams>(api, &ServersListReply { servers })
        }
        ServersSaveParams::NAME => {
            // The usual text can quote what was sent, and that can be a token.
            let sent = params(request).map_err(|_| {
                ApiError::new(ErrorCode::BadParams, "a field is missing or not valid")
            });
            let ServersSaveParams { server } = sent?;
            api.servers
                .save(server)
                .await
                .map_err(|error| match error {
                    SaveError::Refused(error) => {
                        ApiError::new(ErrorCode::BadParams, error.to_string())
                    }
                    SaveError::Helper(error) => failed(api, &error),
                })?;
            result::<ServersSaveParams>(api, &Done {})
        }
        ServersRemoveParams::NAME => {
            let ServersRemoveParams { server_id } = params(request)?;
            let removed = api.servers.remove(server_id).await;
            removed.map_err(|error| failed(api, &error))?;
            result::<ServersRemoveParams>(api, &Done {})
        }
        ServersFoundParams::NAME => {
            let ServersFoundParams {} = params(request)?;
            let found = api.chats.found_servers().await;
            let servers = found.map_err(|error| failed(api, &error))?;
            result::<ServersFoundParams>(api, &ServersFoundReply { servers })
        }
        ServersShareParams::NAME => {
            let ServersShareParams {
                server,
                agent,
                is_on,
            } = params(request)?;
            let shared = api.chats.share_server(server, agent, is_on).await;
            if !shared.map_err(|error| failed(api, &error))? {
                let reason = "this server can't be used in every agent";
                return Err(ApiError::new(ErrorCode::BadParams, reason));
            }
            result::<ServersShareParams>(api, &Done {})
        }
        ServersImagesParams::NAME => {
            let ServersImagesParams {} = params(request)?;
            let read = api.readers.read(|reader| reader.server_images()).await;
            let images = read.map_err(|error| failed(api, &error))?;
            result::<ServersImagesParams>(api, &ServersImagesReply { images })
        }
        ServersSetImageParams::NAME => {
            set_image(api, params(request)?).await?;
            result::<ServersSetImageParams>(api, &Done {})
        }
        other => Err(unknown_method(other)),
    }
}

async fn set_image(api: &Api, params: ServersSetImageParams) -> Result<(), ApiError> {
    let ServersSetImageParams { server, hash } = params;
    let bad = |text: String| ApiError::new(ErrorCode::BadParams, text);
    if server.is_empty() || server.len() > LONGEST_NAME {
        return Err(bad(format!(
            "a server's name has between 1 and {LONGEST_NAME} bytes"
        )));
    }
    if let Some(hash) = hash.clone() {
        let contents = Arc::clone(&api.contents);
        let read = tokio::task::spawn_blocking(move || contents.read(&hash)).await;
        let read = read.map_err(|error| failed(api, &HelperError::Task(error)))?;
        let bytes = read.map_err(|error| image_error(api, error.into()))?;
        check_server_image(&bytes).map_err(|reason| bad(reason.to_string()))?;
    }
    let saved = api.writer.set_server_image(server, hash).await;
    saved.map_err(|error| image_error(api, error))
}

fn image_error(api: &Api, error: HelperError) -> ApiError {
    match error {
        HelperError::Store(StoreError::ContentMissing(_)) => {
            ApiError::new(ErrorCode::ContentMissing, "the image is not there any more")
        }
        error => failed(api, &error),
    }
}
