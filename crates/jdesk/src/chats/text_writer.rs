//! Has a model write a text in a session of its own, beside the chats.

use std::sync::Arc;
use std::time::Duration;

use jdesk_core::options::{OptionKind, option_id, session_options};
use jdesk_core::settings::ChosenModel;
use serde_json::{Value, json};

use super::beside::{Opening, SideSession};
use super::error::ChatError;
use super::places::SidePlace;
use super::plan_check;
use super::{Reason, Services};
use crate::acp::AgentError;

/// How long the model may take for one text.
const WRITE_LIMIT: Duration = Duration::from_secs(5 * 60);
/// The effort level that a text is written with, for a model that has it.
const EFFORT: &str = "low";

/// Sends one prompt and gives the model's reply.
pub async fn write(
    services: &Arc<Services>,
    place: &SidePlace,
    model: &ChosenModel,
    prompt: &str,
    reason: Option<Reason>,
) -> Result<String, ChatError> {
    let agent = services.agent(model.agent).await?;
    let own_servers = services.servers.own_names(&agent).await?;
    let session = agent.text_session(&own_servers);
    let opening = Opening {
        meta: session.meta,
        reason,
        command: Some(session.command),
        ..Opening::default()
    };
    let session = SideSession::open(services, Arc::clone(&agent), place, opening).await?;
    let mode = agent.ask_first_mode();
    let answered = match set_up(&session, mode, model.model.as_deref()).await {
        Ok(()) => send(&session, prompt).await,
        Err(error) => Err(error),
    };
    let words = session.take_words(agent.as_ref());
    session.end().await?;
    plan_check::after_turn(services, model.agent);
    answered?;
    Ok(words)
}

/// Puts the session in the mode where it asks before it acts, and every request of it is refused. Then sets the model.
async fn set_up(session: &SideSession, mode: &str, model: Option<&str>) -> Result<(), AgentError> {
    let params = json!({ "sessionId": session.id, "modeId": mode });
    let what = format!("the mode {mode}");
    session.agent.ask("session/set_mode", params, &what).await?;
    let mut config = session.opened["configOptions"].clone();
    if let Some(model) = model {
        config = set_option(session, &config, OptionKind::Model, model).await?;
    }
    let efforts = session_options(&config).efforts;
    if efforts.iter().any(|effort| effort.value == EFFORT) {
        set_option(session, &config, OptionKind::Effort, EFFORT).await?;
    }
    Ok(())
}

/// Gives the session's options as they are then.
async fn set_option(
    session: &SideSession,
    config: &Value,
    option: OptionKind,
    value: &str,
) -> Result<Value, AgentError> {
    let name = option.name();
    let id = option_id(config, option).ok_or(AgentError::NoSuchSetting(name))?;
    let params = json!({ "sessionId": session.id, "configId": id, "value": value });
    let what = format!("the {name} {value}");
    let agent = &session.agent;
    let mut reply = agent
        .ask("session/set_config_option", params, &what)
        .await?;
    Ok(reply["configOptions"].take())
}

async fn send(session: &SideSession, prompt: &str) -> Result<(), AgentError> {
    let what = "to write the text";
    let params = json!({
        "sessionId": session.id,
        "prompt": [{ "type": "text", "text": prompt }],
    });
    let agent = &session.agent;
    let reply = agent
        .ask_within(WRITE_LIMIT, "session/prompt", params, what)
        .await?;
    match reply["stopReason"].as_str() {
        Some("end_turn") => Ok(()),
        // The text is not whole then.
        reason => Err(AgentError::Refused {
            what: what.to_string(),
            reason: format!("it stopped with {}", reason.unwrap_or("no reason")),
        }),
    }
}
