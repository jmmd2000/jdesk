//! What is said to every agent before a session is open in it.

use std::path::PathBuf;
use std::time::Duration;

use agent_client_protocol::v1::ConnectionTo;
use agent_client_protocol::{Agent as AgentRole, Error, is_incoming_transport_closed};
use jdesk_core::agent::{Agent, SignIn, account_from_status, asks_for_sign_in, sign_in_text};
use jdesk_core::translate::error_text;
use serde_json::{Value, json};
use tokio::time::timeout;

use super::connection::ask;
use crate::error::HelperError;
use crate::writer::Writer;

pub const PROTOCOL_VERSION: i64 = 1;

/// Why an agent did not do what it was asked before or beside a chat's turns. The user reads the text.
#[derive(Debug, thiserror::Error)]
pub enum AgentError {
    #[error("The agent has reached its hourly limit for automatic starts.")]
    AutomaticStartLimit,
    #[error("The agent speaks version {0} of ACP, and jdesk speaks version {PROTOCOL_VERSION}.")]
    WrongProtocol(Value),
    /// The text names the command that signs in.
    #[error("{0}")]
    NotSignedIn(String),
    #[error("The agent refused {what}: {reason}")]
    Refused { what: String, reason: String },
    #[error("The chat is open in another program.")]
    OpenElsewhere,
    #[error("The agent has no setting for the {0}.")]
    NoSuchSetting(&'static str),
    #[error("The agent did not answer within {} seconds.", .0.as_secs())]
    TooSlow(Duration),
    #[error("The folder {} would make the agent run something.", .0.display())]
    NotTrusted(PathBuf),
    #[error("jdesk could not start the agent: {0}")]
    Helper(#[from] HelperError),
    /// In a chat, the agent's exit comes as an event of its own, with the reason.
    #[error("The agent closed its output.")]
    Closed,
}

/// Says hello. Gives the agent's reply to `initialize`. Fails when the agent says that the user has to sign in first.
pub async fn greet(
    agent: &dyn Agent,
    client: &ConnectionTo<AgentRole>,
    writer: &Writer,
) -> Result<Value, AgentError> {
    let params = json!({
        "protocolVersion": PROTOCOL_VERSION,
        "clientInfo": { "name": "jdesk", "version": env!("JDESK_VERSION") },
        "clientCapabilities": agent.client_capabilities(),
    });
    let reply = ask(client, "initialize", params)
        .await
        .map_err(refused(agent, "to start"))?;
    if reply["protocolVersion"] != PROTOCOL_VERSION {
        return Err(AgentError::WrongProtocol(reply["protocolVersion"].clone()));
    }
    let status = ask(client, "auth/status", json!({})).await.ok();
    if let Some(account) = status.as_ref().and_then(account_from_status) {
        let _ = writer.save_account(agent.kind(), account);
    }
    if agent.sign_in(status.as_ref()) == SignIn::Needed {
        return Err(not_signed_in(agent));
    }
    Ok(reply)
}

/// Fails when the stored sign-in no longer works. It never starts a new one. An agent may ask its vendor, which takes
/// seconds.
pub async fn try_sign_in(
    agent: &dyn Agent,
    client: &ConnectionTo<AgentRole>,
) -> Result<(), AgentError> {
    let Some(call) = agent.sign_in_call() else {
        return Ok(());
    };
    let params = json!({ "methodId": call.method_id });
    match timeout(call.time_limit, ask(client, "authenticate", params)).await {
        Ok(Ok(_)) => Ok(()),
        Ok(Err(error)) if is_incoming_transport_closed(&error) => Err(AgentError::Closed),
        Ok(Err(_)) | Err(_) => Err(not_signed_in(agent)),
    }
}

/// For use with `map_err`. `what` is what was asked of the agent.
pub fn refused(agent: &dyn Agent, what: impl Into<String>) -> impl FnOnce(Error) -> AgentError {
    let what = what.into();
    move |error| {
        if is_incoming_transport_closed(&error) {
            return AgentError::Closed;
        }
        let error = error_value(&error);
        if asks_for_sign_in(&error) {
            return not_signed_in(agent);
        }
        let reason = error_text(&error);
        AgentError::Refused { what, reason }
    }
}

/// Whether the agent is signed in, by what came of opening a session. `None` when that does not tell.
pub fn shows_sign_in<Opened>(opened: &Result<Opened, AgentError>) -> Option<bool> {
    match opened {
        Ok(_) => Some(true),
        Err(AgentError::NotSignedIn(_)) => Some(false),
        Err(_) => None,
    }
}

fn not_signed_in(agent: &dyn Agent) -> AgentError {
    AgentError::NotSignedIn(sign_in_text(agent))
}

pub fn error_value(error: &Error) -> Value {
    serde_json::to_value(error).unwrap_or_default()
}
