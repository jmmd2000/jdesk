//! The methods of the user's list of MCP servers. No reply has a secret in it.

use jdesk_core::api::{
    Done, ErrorCode, Method, RequestMessage, ServersListParams, ServersListReply,
    ServersRemoveParams, ServersSaveParams,
};
use serde_json::Value;

use super::Api;
use super::client::{ApiError, failed, params, result, unknown_method};
use crate::servers::SaveError;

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
        other => Err(unknown_method(other)),
    }
}
