//! What Claude tells of the MCP servers of a session.

use serde_json::Value;

use crate::agent::Translated;
use crate::line::RawLine;
use crate::mcp_use::{ServerCall, ServerState, StoredCall, states_change};

/// Claude tells of a server from the client that did not start, in the `_meta` of a message.
pub fn add_states(line: &RawLine, translated: Translated) -> Translated {
    let facts = &line.message["params"]["update"]["_meta"]["claudeCode"];
    if facts["kind"] != "mcpServerStatus" {
        return translated;
    }
    let state = match facts["status"].as_str() {
        Some("failed") => ServerState::Failed,
        Some("needs-auth") => ServerState::NeedsSignIn,
        _ => return translated,
    };
    // It has one name, or a list of them.
    let several = facts["servers"].as_array().into_iter().flatten();
    let names: Vec<&str> = several
        .chain([&facts["server"]])
        .filter_map(Value::as_str)
        .collect();
    match translated {
        Translated::Update(mut changes) => {
            changes.push(states_change(&names, state));
            Translated::Update(changes)
        }
        other => other,
    }
}

/// The tool of a server has a name such as `mcp__tides__list`. An approval has it in `name`.
pub fn call(call: &StoredCall) -> Option<ServerCall> {
    let meta = call.extra.get("_meta");
    let name = meta
        .and_then(|meta| meta["claudeCode"]["toolName"].as_str())
        .or_else(|| call.extra.get("name")?.as_str())?;
    let (server, tool) = name.strip_prefix("mcp__")?.split_once("__")?;
    Some(ServerCall {
        server: server.to_string(),
        tool: tool.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::testing::raw;

    #[test]
    fn several_servers_can_be_told_of_at_once() {
        let states = |facts: Value| {
            let line =
                raw(&json!({ "params": { "update": { "_meta": { "claudeCode": facts } } } }));
            add_states(&line, Translated::Update(Vec::new()))
        };
        let told = states(
            json!({ "kind": "mcpServerStatus", "servers": ["tides", "lamps"], "status": "needs-auth" }),
        );
        let expected = states_change(&["tides", "lamps"], ServerState::NeedsSignIn);
        assert_eq!(told, Translated::Update(vec![expected]));
        // A status that is not known is left out.
        let told = states(json!({ "kind": "mcpServerStatus", "server": "tides", "status": "new" }));
        assert_eq!(told, Translated::Update(Vec::new()));
    }
}
