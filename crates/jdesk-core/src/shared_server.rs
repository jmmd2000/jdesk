//! The switch "Use in every agent" on a server that the user has set up in an agent.
//!
//! What is kept is the name of the server and the agent whose config has it. The rest is read again at each start of a chat.

use serde::Serialize;
use ts_rs::TS;

use crate::mcp_server::StoredServer;
use crate::record::Agent;
use crate::subagent_tools::SERVER_NAME;
use crate::user_server::{Obstacle, ReadServer, UserServer};

/// A server that is switched on for every agent. No two have the same name, whatever the case of its letters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SharedServer {
    pub server: String,
    /// The agent whose config it is read from.
    pub agent: Agent,
}

/// What an agent's own config has.
pub struct AgentServers {
    pub agent: Agent,
    pub servers: Vec<UserServer>,
}

/// A server that at least one agent has in the user's own config. Nothing but its name comes from there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct FoundServer {
    pub name: String,
    /// The agents that have it. Two servers of one name are two rows when their addresses or commands differ.
    pub agents: Vec<Agent>,
    /// The ID of the same server on jdesk's own list. Its switch is there.
    pub listed_id: Option<String>,
    pub sharing: Sharing,
    /// Whether it has a secret that an agent would get.
    pub has_token: bool,
}

/// Whether the other agents get a server, or why they can't.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum Sharing {
    On,
    Off,
    /// Every agent has it by itself, or it is on jdesk's own list.
    NotNeeded,
    /// Another server has the name, in jdesk or in each agent that would get this one.
    NameTaken,
    /// It is signed in to through the browser, in each agent.
    NeedsSignIn,
    /// Its config names an environment variable that is not set.
    MissingVariable,
    /// It has something that jdesk can't hand to another agent.
    Unsupported,
}

/// The same server in one or more agents.
struct Group<'a> {
    copies: Vec<(Agent, &'a UserServer)>,
}

impl Group<'_> {
    fn name(&self) -> &str {
        &self.copies[0].1.name
    }

    fn has_name(&self, name: &str) -> bool {
        self.name().eq_ignore_ascii_case(name)
    }

    /// The copy that is handed on: the one that was chosen, or else the first that can be.
    fn source(&self, chosen: &[SharedServer]) -> (Agent, &UserServer) {
        let chosen = self
            .copies
            .iter()
            .find(|(agent, server)| is_chosen(chosen, *agent, server));
        let usable = || self.copies.iter().find(|(_, server)| server.setup.is_ok());
        *chosen.or_else(usable).unwrap_or(&self.copies[0])
    }

    fn is_on(&self, chosen: &[SharedServer]) -> bool {
        let (agent, server) = self.source(chosen);
        server.setup.is_ok() && is_chosen(chosen, agent, server)
    }
}

fn is_chosen(chosen: &[SharedServer], agent: Agent, server: &UserServer) -> bool {
    chosen
        .iter()
        .any(|one| one.agent == agent && one.server.eq_ignore_ascii_case(&server.name))
}

fn is_listed(name: &str, listed: &[StoredServer]) -> bool {
    let has_name = |server: &StoredServer| server.name().eq_ignore_ascii_case(name);
    name.eq_ignore_ascii_case(SERVER_NAME) || listed.iter().any(has_name)
}

fn groups(found: &[AgentServers]) -> Vec<Group<'_>> {
    let mut groups: Vec<Group> = Vec::new();
    for AgentServers { agent, servers } in found {
        for server in servers {
            let same = groups.iter_mut().find(|group| {
                let (_, first) = group.copies[0];
                group.has_name(&server.name)
                    && server.identity.is_some()
                    && first.identity == server.identity
            });
            match same {
                Some(group) => group.copies.push((*agent, server)),
                None => groups.push(Group {
                    copies: vec![(*agent, server)],
                }),
            }
        }
    }
    groups
}

/// One row for each server that the agents have by themselves, in the order of their names. `listed` is jdesk's own list.
pub fn found_servers(
    found: &[AgentServers],
    listed: &[StoredServer],
    chosen: &[SharedServer],
) -> Vec<FoundServer> {
    let groups = groups(found);
    let mut rows: Vec<FoundServer> = groups
        .iter()
        .map(|group| {
            let (_, source) = group.source(chosen);
            let same = listed.iter().find(|server| {
                group.has_name(server.name()) && source.identity == Some(server.identity())
            });
            FoundServer {
                name: group.name().to_string(),
                agents: group.copies.iter().map(|(agent, _)| *agent).collect(),
                listed_id: same.map(|server| server.id().to_string()),
                sharing: match same {
                    Some(_) => Sharing::NotNeeded,
                    None => sharing(group, &groups, found, listed, chosen),
                },
                has_token: source
                    .setup
                    .as_ref()
                    .is_ok_and(|read| !read.server.secrets().is_empty()),
            }
        })
        .collect();
    rows.sort_by_key(|row| row.name.to_lowercase());
    rows
}

fn sharing(
    group: &Group,
    groups: &[Group],
    found: &[AgentServers],
    listed: &[StoredServer],
    chosen: &[SharedServer],
) -> Sharing {
    if group.copies.len() == found.len() {
        return Sharing::NotNeeded;
    }
    let (_, source) = group.source(chosen);
    match source.setup {
        Err(Obstacle::NeedsSignIn) => return Sharing::NeedsSignIn,
        Err(Obstacle::MissingVariable) => return Sharing::MissingVariable,
        Err(Obstacle::Unsupported) => return Sharing::Unsupported,
        Ok(_) => {}
    }
    let mut others = groups
        .iter()
        .filter(|other| !std::ptr::eq(*other, group) && other.has_name(group.name()));
    let has_name = |agent: &AgentServers| {
        let mut servers = agent.servers.iter();
        servers.any(|server| group.has_name(&server.name))
    };
    if is_listed(group.name(), listed)
        || others.any(|other| other.is_on(chosen))
        || found.iter().all(has_name)
    {
        return Sharing::NameTaken;
    }
    if group.is_on(chosen) {
        Sharing::On
    } else {
        Sharing::Off
    }
}

/// The agent to read a server from once it is switched on. `agent` is one that has it. `None` when it can't be.
pub fn source_of(
    name: &str,
    agent: Agent,
    found: &[AgentServers],
    listed: &[StoredServer],
    chosen: &[SharedServer],
) -> Option<Agent> {
    let groups = groups(found);
    let is_this = |group: &&Group| {
        let mut copies = group.copies.iter();
        copies.any(|(owner, server)| *owner == agent && server.name == name)
    };
    let group = groups.iter().find(is_this)?;
    let sharing = sharing(group, &groups, found, listed, chosen);
    let can_be = matches!(sharing, Sharing::On | Sharing::Off);
    can_be.then(|| group.source(chosen).0)
}

/// The servers that are switched on and that are still in the config they are read from. One whose name is on jdesk's own
/// list by now is left out.
pub fn shared_servers(
    found: Vec<AgentServers>,
    listed: &[StoredServer],
    chosen: &[SharedServer],
) -> Vec<ReadServer> {
    found
        .into_iter()
        .flat_map(|AgentServers { agent, servers }| {
            servers.into_iter().map(move |server| (agent, server))
        })
        .filter(|(agent, server)| {
            is_chosen(chosen, *agent, server) && !is_listed(&server.name, listed)
        })
        .filter_map(|(_, server)| server.setup.ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;
    use crate::mcp_server::{McpServer, ServerConnection};
    use crate::user_server::user_servers_in_json;

    fn command(name: &str, command: &str) -> String {
        format!(r#""{name}": {{ "command": "{command}" }}"#)
    }

    fn sign_in(name: &str) -> String {
        format!(r#""{name}": {{ "type": "http", "url": "https://{name}.example/mcp" }}"#)
    }

    fn with_key(name: &str) -> String {
        format!(
            r#""{name}": {{ "type": "http", "url": "https://{name}.example/mcp/", "headers": {{ "X-Key": "made-up-4417" }} }}"#
        )
    }

    /// What Claude, Codex and Antigravity have.
    fn found(entries: [&[String]; 3]) -> Vec<AgentServers> {
        let agents = Agent::ALL.into_iter().zip(entries);
        agents
            .map(|(agent, entries)| {
                let config = format!(r#"{{ "mcpServers": {{ {} }} }}"#, entries.join(","));
                AgentServers {
                    agent,
                    servers: user_servers_in_json(&config, &HashMap::new()).unwrap(),
                }
            })
            .collect()
    }

    fn on(server: &str, agent: Agent) -> SharedServer {
        SharedServer {
            server: server.to_string(),
            agent,
        }
    }

    fn listed(name: &str, command: &str) -> StoredServer {
        let connection = ServerConnection::Command {
            command: command.to_string(),
            arguments: Vec::new(),
            variables: Vec::new(),
        };
        let server = McpServer {
            id: "one".to_string(),
            name: name.to_string(),
            is_on: true,
            connection,
        };
        let Ok(server) = StoredServer::new(server, &[]) else {
            panic!("it was refused");
        };
        server
    }

    fn states(
        found: &[AgentServers],
        listed: &[StoredServer],
        chosen: &[SharedServer],
    ) -> Vec<(String, Vec<Agent>, Sharing)> {
        let rows = found_servers(found, listed, chosen);
        rows.into_iter()
            .map(|row| (row.name, row.agents, row.sharing))
            .collect()
    }

    fn row(name: &str, agents: &[Agent], sharing: Sharing) -> (String, Vec<Agent>, Sharing) {
        (name.to_string(), agents.to_vec(), sharing)
    }

    #[test]
    fn the_same_server_in_two_agents_is_one_row() {
        use Agent::{Antigravity, Claude, Codex};
        let found = found([
            &[command("tides", "tides"), sign_in("notes")],
            &[command("Tides", "tides"), with_key("notes")],
            &[command("bells", "bells")],
        ]);
        let expected = [
            row("bells", &[Antigravity], Sharing::Off),
            row("notes", &[Claude, Codex], Sharing::Off),
            row("tides", &[Claude, Codex], Sharing::Off),
        ];
        assert_eq!(states(&found, &[], &[]), expected);
        // Only one of the two has a key to hand on.
        let source = source_of("notes", Claude, &found, &[], &[]);
        assert_eq!(source, Some(Codex));
    }

    #[test]
    fn of_two_servers_with_one_name_only_one_can_be_on() {
        use Agent::{Antigravity, Claude, Codex};
        let two = [command("tides", "tides"), command("tides", "other")];
        let found_two = found([&two[..1], &two[1..], &[]]);
        let expected = [
            row("tides", &[Claude], Sharing::Off),
            row("tides", &[Codex], Sharing::Off),
        ];
        assert_eq!(states(&found_two, &[], &[]), expected);
        let chosen = [on("tides", Codex)];
        let expected = [
            row("tides", &[Claude], Sharing::NameTaken),
            row("tides", &[Codex], Sharing::On),
        ];
        assert_eq!(states(&found_two, &[], &chosen), expected);
        assert_eq!(source_of("tides", Claude, &found_two, &[], &chosen), None);

        // No agent is left that could get either.
        let found_three = found([&two[..1], &two[1..], &two[1..]]);
        let expected = [
            row("tides", &[Claude], Sharing::NameTaken),
            row("tides", &[Codex, Antigravity], Sharing::NameTaken),
        ];
        assert_eq!(states(&found_three, &[], &[]), expected);
    }

    #[test]
    fn a_server_of_jdesks_own_list_keeps_its_switch_and_its_name() {
        use Agent::{Claude, Codex};
        let same = [command("tides", "tides")];
        let other = [command("tides", "other"), command("jdesk", "mine")];
        let found = found([&same, &other, &[]]);
        let listed = [listed("tides", "tides")];
        let chosen = [on("tides", Codex)];
        let rows = found_servers(&found, &listed, &chosen);
        assert_eq!(rows[1].listed_id.as_deref(), Some("one"));
        let expected = [
            row("jdesk", &[Codex], Sharing::NameTaken),
            row("tides", &[Claude], Sharing::NotNeeded),
            row("tides", &[Codex], Sharing::NameTaken),
        ];
        assert_eq!(states(&found, &listed, &chosen), expected);
        assert_eq!(shared_servers(found, &listed, &chosen).len(), 0);
    }

    #[test]
    fn a_server_that_every_agent_has_or_that_needs_a_sign_in_has_no_switch() {
        let claude = [command("tides", "tides"), sign_in("notes")];
        let found = found([&claude, &claude[..1], &claude[..1]]);
        let expected = [
            row("notes", &[Agent::Claude], Sharing::NeedsSignIn),
            row("tides", &Agent::ALL, Sharing::NotNeeded),
        ];
        assert_eq!(states(&found, &[], &[on("notes", Agent::Claude)]), expected);
    }

    #[test]
    fn a_server_is_handed_on_only_while_the_agent_it_is_read_from_has_it() {
        let chosen = [on("Tides", Agent::Claude)];
        let tides = [command("tides", "tides")];
        let names = |found: Vec<AgentServers>| -> Vec<String> {
            let shared = shared_servers(found, &[], &chosen);
            shared
                .iter()
                .map(|read| read.server.name().to_string())
                .collect()
        };
        assert_eq!(names(found([&tides, &tides, &[]])), ["tides"]);
        assert_eq!(names(found([&[], &tides, &[]])), Vec::<String>::new());
        let expected = [row("tides", &[Agent::Codex], Sharing::Off)];
        assert_eq!(states(&found([&[], &tides, &[]]), &[], &chosen), expected);
    }
}
