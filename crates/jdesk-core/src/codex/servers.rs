//! What Codex tells of the MCP servers of a session.

use crate::agent::Translated;
use crate::change::Change;
use crate::mcp_use::{ServerCall, ServerState, StoredCall, states_change};

/// The start of the ID of a call that stands for a server of the client's that did not start. The server's name and a
/// UUID follow.
const STARTUP: &str = "mcp_startup.";

pub fn add_states(translated: Translated) -> Translated {
    let Translated::Update(mut changes) = translated else {
        return translated;
    };
    let mut news = Vec::new();
    for change in &changes {
        if let Change::ToolCall(call) = change
            && let Some(rest) = call.agent_tool_id.strip_prefix(STARTUP)
            && let Some((name, _)) = rest.rsplit_once('.')
        {
            // A name on jdesk's list has only characters that the adapter leaves as they are.
            news.push(states_change(&[name], ServerState::Failed));
        }
    }
    changes.extend(news);
    Translated::Update(changes)
}

/// Codex marks the call, and gives it the title `<server>: <tool>`.
pub fn call(call: &StoredCall) -> Option<ServerCall> {
    if call.extra.get("_meta")?["is_mcp_tool_call"] != true {
        return None;
    }
    let (server, tool) = call.title.rsplit_once(": ")?;
    Some(ServerCall {
        server: server.to_string(),
        tool: tool.to_string(),
    })
}
