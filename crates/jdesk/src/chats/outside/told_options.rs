//! Reads what the last reply of a session from outside ran on, so that its chat goes on with the same.

use jdesk_core::options::{OptionKind, chosen_options, session_options};
use jdesk_core::record::{Chat, OutsideSession, Table};
use serde_json::{Map, Value, json};

use super::super::error::ChatError;
use super::super::{Services, patch};
use crate::acp::refused;

/// Gives the chat what the session last ran on. What the user chose for the chat stays: it is another than the session had
/// when it was last asked. A model that the agent no longer offers leaves the chat with the agent's default.
///
/// The agent runs no hook and no MCP server of the folder for it, so it needs no trust.
pub async fn note_told_options(
    services: &Services,
    chat: &Chat,
    session: &OutsideSession,
    reason: Option<super::super::Reason>,
) -> Result<(), ChatError> {
    let mut lease = services
        .outside
        .seat(session.agent)
        .take(services, reason)
        .await?;
    let kinds = lease.agent.told_options();
    if kinds.is_empty() {
        return Ok(());
    }
    let params = json!({ "sessionId": session.session_id, "cwd": session.folder });
    let reply = lease.ask("session/options", params).await?.reply;
    let reply = reply.map_err(refused(
        lease.agent.as_ref(),
        "to tell the session's options",
    ))?;
    let config = &reply["configOptions"];
    let (offered, chosen) = (session_options(config), chosen_options(config));

    let mut told = Map::new();
    let mut taken_over = Map::new();
    for kind in kinds {
        let (value, before, own) = match kind {
            OptionKind::Model => (&chosen.model, &session.model, &chat.model),
            OptionKind::Effort => (&chosen.effort, &session.effort, &chat.effort),
            OptionKind::Mode => continue,
        };
        let is_offered = |value: &&String| {
            let mut choices = offered.choices(*kind).iter();
            choices.any(|choice| choice.value == **value)
        };
        let value: Value = json!(value.as_ref().filter(is_offered));
        if own == before && json!(own) != value {
            taken_over.insert(kind.name().to_string(), value.clone());
        }
        if json!(before) != value {
            told.insert(kind.name().to_string(), value);
        }
    }
    let rows = [
        (Table::OutsideSession, &session.id, told),
        (Table::Chat, &chat.id, taken_over),
    ];
    let rows: Vec<_> = rows
        .into_iter()
        .filter(|(_, _, fields)| !fields.is_empty())
        .map(|(table, id, fields)| patch(table, id, Value::Object(fields)))
        .collect();
    if !rows.is_empty() {
        services.writer.write(rows).await?;
    }
    Ok(())
}
