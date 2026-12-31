//! The MCP servers of a chat: which ones it has, what its agent tells of them, and how often it has called their tools.
//!
//! No agent lists the tools of a server over ACP, and none says that a server works. Claude and Codex tell of a server
//! from jdesk's list that did not start. Antigravity tells nothing.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use ts_rs::TS;

use crate::change::Change;
use crate::record::Agent;
use crate::subagent_tools::{SERVER_NAME, WAIT_TOOL};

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
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct ServerCall {
    pub server: String,
    pub tool: String,
}

impl ServerCall {
    /// Whether it is the wait for subagents, by the names of the server and the tool. A server of the user's can have the
    /// same name, which `has_own_name` tells.
    pub fn is_own_wait(&self) -> bool {
        self.server == SERVER_NAME && self.tool == WAIT_TOOL
    }
}

/// Whether one of these servers can't be told from jdesk's own by the name of a call.
pub fn has_own_name(started: &[StartedServer]) -> bool {
    started
        .iter()
        .any(|server| name_in_tools(&server.name).eq_ignore_ascii_case(SERVER_NAME))
}

/// A stored tool call, as far as it tells of a server.
#[derive(Debug, Clone, PartialEq)]
pub struct StoredCall {
    pub title: String,
    pub extra: Map<String, Value>,
}

/// A stored tool call with its agent and the number of its turn in the chat, from 1.
#[derive(Debug, Clone, PartialEq)]
pub struct CallInTurn {
    pub agent: Agent,
    pub turn: u32,
    pub call: StoredCall,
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
    /// The turns that called it, in order. A turn that didn't is left out.
    pub turns: Vec<CallingTurn>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct CalledTool {
    pub name: String,
    pub calls: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct CallingTurn {
    /// The number of the turn in the chat, from 1.
    pub turn: u32,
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

/// Joins the servers that the agent started with and the ones that the chat has called. Each call comes with the number of
/// its turn. jdesk's own server is left out.
pub fn chat_servers(
    started: &[StartedServer],
    segment_extra: &Map<String, Value>,
    calls: impl IntoIterator<Item = (u32, ServerCall)>,
) -> Vec<ChatServer> {
    let states = segment_extra.get(STATES).unwrap_or(&Value::Null);
    let mut servers: Vec<ChatServer> = started
        .iter()
        .map(|server| ChatServer {
            name: server.name.clone(),
            origin: Some(server.origin),
            state: serde_json::from_value(states[&server.name].clone()).ok(),
            tools: Vec::new(),
            turns: Vec::new(),
        })
        .collect();

    for (turn, call) in calls {
        let known = servers.iter().position(|known| {
            known.name == call.server || name_in_tools(&known.name) == call.server
        });
        if known.is_none() && call.server == SERVER_NAME {
            continue;
        }
        let place = known.unwrap_or_else(|| {
            servers.push(ChatServer {
                name: call.server,
                origin: None,
                state: None,
                tools: Vec::new(),
                turns: Vec::new(),
            });
            servers.len() - 1
        });
        servers[place].count(turn, &call.tool);
    }
    for server in &mut servers {
        server.tools.sort_by(|one, other| {
            let by_calls = other.calls.cmp(&one.calls);
            by_calls.then_with(|| one.name.cmp(&other.name))
        });
        server.turns.sort_by_key(|calling| calling.turn);
    }
    servers
}

impl ChatServer {
    fn count(&mut self, turn: u32, tool: &str) {
        match self.tools.iter_mut().find(|called| called.name == tool) {
            Some(called) => called.calls += 1,
            None => self.tools.push(CalledTool {
                name: tool.to_string(),
                calls: 1,
            }),
        }
        match self.turns.iter_mut().find(|calling| calling.turn == turn) {
            Some(calling) => calling.calls += 1,
            None => self.turns.push(CallingTurn { turn, calls: 1 }),
        }
    }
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
            (4, call("my_tides", "read")),
            (1, call("bells", "ring")),
            (4, call("my_tides", "list")),
            // Another agent writes the same name in full.
            (2, call("my tides", "list")),
            (3, call(SERVER_NAME, "start_subagent")),
        ];
        let servers = chat_servers(&started, &extra, calls);
        let tool = |name: &str, calls: u32| CalledTool {
            name: name.to_string(),
            calls,
        };
        assert_eq!(servers[0].tools, [tool("list", 2), tool("read", 1)]);
        let turns = [
            CallingTurn { turn: 2, calls: 1 },
            CallingTurn { turn: 4, calls: 2 },
        ];
        assert_eq!(servers[0].turns, turns);
        assert_eq!(
            (servers[0].state, servers[1].state),
            (None, Some(ServerState::Failed))
        );
        assert_eq!(servers.len(), 3);
        assert_eq!(
            (servers[2].name.as_str(), servers[2].origin),
            ("bells", None)
        );
    }
}
