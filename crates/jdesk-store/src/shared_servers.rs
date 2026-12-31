//! The MCP servers of the agents that are switched on for every agent. Only names are kept.

use jdesk_core::record::Agent;
use jdesk_core::shared_server::SharedServer;

use crate::{Database, Reader, StoreError};

impl Database {
    /// Switches a server on. It takes the place of one with the same name from another agent.
    pub fn share_server(&self, shared: &SharedServer) -> Result<(), StoreError> {
        self.connection.execute(
            "INSERT OR REPLACE INTO shared_server (server, agent) VALUES (?1, ?2)",
            [&shared.server, shared.agent.name()],
        )?;
        Ok(())
    }

    /// Switches the server with this name off.
    pub fn stop_sharing_server(&self, server: &str) -> Result<(), StoreError> {
        self.connection
            .execute("DELETE FROM shared_server WHERE server = ?1", [server])?;
        Ok(())
    }
}

impl Reader {
    pub fn shared_servers(&self) -> Result<Vec<SharedServer>, StoreError> {
        let agents = Agent::ALL.into_iter();
        let of_agent = |agent: Agent| -> Result<Vec<SharedServer>, StoreError> {
            let servers = self
                .connection
                .prepare_cached("SELECT server FROM shared_server WHERE agent = ?1")?
                .query_map([agent.name()], |row| {
                    Ok(SharedServer {
                        server: row.get(0)?,
                        agent,
                    })
                })?
                .collect::<Result<Vec<SharedServer>, rusqlite::Error>>()?;
            Ok(servers)
        };
        let servers = agents.map(of_agent).collect::<Result<Vec<_>, _>>()?;
        Ok(servers.concat())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::folder;

    #[test]
    fn a_name_is_switched_on_for_one_agent_only() {
        let parent = tempfile::tempdir().unwrap();
        let folder = folder(&parent);
        let database = Database::open(&folder).unwrap();
        let shared = |server: &str, agent| SharedServer {
            server: server.to_string(),
            agent,
        };
        for one in [
            shared("tides", Agent::Claude),
            shared("bells", Agent::Codex),
            shared("Tides", Agent::Antigravity),
        ] {
            database.share_server(&one).unwrap();
        }
        let reader = Reader::open(&folder).unwrap();
        let expected = [
            shared("bells", Agent::Codex),
            shared("Tides", Agent::Antigravity),
        ];
        assert_eq!(reader.shared_servers().unwrap(), expected);
        database.stop_sharing_server("TIDES").unwrap();
        assert_eq!(reader.shared_servers().unwrap(), expected[..1]);
    }
}
