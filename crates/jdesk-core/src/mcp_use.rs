//! The MCP servers of a chat: which ones it has, what its agent tells of them, and how often it has called their tools.
//!
//! No agent lists the tools of a server over ACP, and none says that a server works. Claude and Codex tell of a server
//! from jdesk's list that did not start. Antigravity tells nothing.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use ts_rs::TS;

use crate::change::Change;

/// The field in a segment's `extra` with the state of each server that its agent told of.
const STATES: &str = "server_states";

/// Where a server of a chat is from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ServerOrigin {
    /// The agent's own config.
    Agent,
    /// The user's list in jdesk.
    Jdesk,
}

/// A server that an agent started with.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StartedServer {
    pub name: String,
    pub origin: ServerOrigin,
}

/// What an agent tells of a server that it can't use.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ServerState {
    Failed,
    NeedsSignIn,
}

/// A call to a tool of a server.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct ServerCall {
    pub server: String,
    pub tool: String,
}

/// A stored tool call, as far as it tells of a server.
#[derive(Debug, Clone, PartialEq)]
pub struct StoredCall {
    pub title: String,
    pub extra: Map<String, Value>,
}

/// One MCP server of a chat.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct ChatServer {
    pub name: String,
    /// Null for a server that is known only by its calls, such as one of a plugin.
    pub origin: Option<ServerOrigin>,
    /// Null when the agent has told nothing of it.
    pub state: Option<ServerState>,
    /// The tools that the chat has called, the most used first.
    pub tools: Vec<CalledTool>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct CalledTool {
    pub name: String,
    pub calls: u32,
}

/// Keeps that these servers of the segment are in a state.
pub fn states_change(names: &[&str], state: ServerState) -> Change {
    let states: Map<String, Value> = names
        .iter()
        .map(|name| ((*name).to_string(), json!(state)))
        .collect();
    Change::SegmentExtra(Map::from_iter([(
        STATES.to_string(),
        Value::Object(states),
    )]))
}

/// Forgets what an earlier start told of the servers.
pub fn no_states() -> Change {
    Change::SegmentExtra(Map::from_iter([(STATES.to_string(), Value::Null)]))
}

/// Joins the servers that the agent started with and the ones that the chat has called.
pub fn chat_servers(
    started: &[StartedServer],
    segment_extra: &Map<String, Value>,
    calls: impl IntoIterator<Item = ServerCall>,
) -> Vec<ChatServer> {
    let states = segment_extra.get(STATES).unwrap_or(&Value::Null);
    let mut servers: Vec<ChatServer> = started
        .iter()
        .map(|server| ChatServer {
            name: server.name.clone(),
            origin: Some(server.origin),
            state: serde_json::from_value(states[&server.name].clone()).ok(),
            tools: Vec::new(),
        })
        .collect();

    let mut counts: BTreeMap<ServerCall, u32> = BTreeMap::new();
    for call in calls {
        *counts.entry(call).or_default() += 1;
    }
    for (ServerCall { server, tool }, calls) in counts {
        let known = servers
            .iter_mut()
            .find(|known| known.name == server || name_in_tools(&known.name) == server);
        let tool = CalledTool { name: tool, calls };
        match known {
            Some(known) => known.tools.push(tool),
            None => servers.push(ChatServer {
                name: server,
                origin: None,
                state: None,
                tools: vec![tool],
            }),
        }
    }
    for server in &mut servers {
        server
            .tools
            .sort_by_key(|tool| std::cmp::Reverse(tool.calls));
    }
    servers
}

/// The name of a server as Claude writes it in the names of its tools.
fn name_in_tools(name: &str) -> String {
    let kept = |character: char| character.is_ascii_alphanumeric() || "-_".contains(character);
    name.chars()
        .map(|character| if kept(character) { character } else { '_' })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn call(server: &str, tool: &str) -> ServerCall {
        ServerCall {
            server: server.to_string(),
            tool: tool.to_string(),
        }
    }

    #[test]
    fn counts_the_calls_of_each_server_also_of_one_that_is_not_known() {
        let started = [
            StartedServer {
                name: "my tides".to_string(),
                origin: ServerOrigin::Agent,
            },
            StartedServer {
                name: "lamps".to_string(),
                origin: ServerOrigin::Jdesk,
            },
        ];
        let Change::SegmentExtra(extra) = states_change(&["lamps"], ServerState::Failed) else {
            panic!("another change");
        };
        let calls = [
            call("my_tides", "read"),
            call("bells", "ring"),
            call("my_tides", "list"),
            call("my_tides", "list"),
        ];
        let servers = chat_servers(&started, &extra, calls);
        let tool = |name: &str, calls: u32| CalledTool {
            name: name.to_string(),
            calls,
        };
        assert_eq!(servers[0].tools, [tool("list", 2), tool("read", 1)]);
        assert_eq!(
            (servers[0].state, servers[1].state),
            (None, Some(ServerState::Failed))
        );
        assert_eq!(
            (servers[2].name.as_str(), servers[2].origin),
            ("bells", None)
        );
    }
}
