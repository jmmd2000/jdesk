//! The MCP servers that an agent has by itself, read from its own config files.
//!
//! Only their names and addresses are read. The parsers skip everything else in the files.

use std::collections::BTreeMap;

use serde::Deserialize;

/// Where an agent keeps its own servers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ServerFiles {
    /// The file with the user's servers, as a path from the home folder.
    pub in_home: &'static str,
    /// The file with a project's servers, as a path from the working folder or one above it.
    pub in_folder: &'static str,
}

/// A server in an agent's own config.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnServer {
    pub name: String,
    /// In the form that `comparable_address` gives. `None` for a server that is a program.
    pub address: Option<String>,
    /// False for one that is switched off in the config.
    pub is_on: bool,
}

type Entries = BTreeMap<String, Entry>;

#[derive(Deserialize)]
struct Entry {
    url: Option<String>,
    /// What Antigravity calls it.
    #[serde(rename = "serverUrl")]
    server_url: Option<String>,
    /// How Codex switches a server off.
    enabled: Option<bool>,
    /// How Antigravity does.
    disabled: Option<bool>,
}

#[derive(Deserialize)]
struct JSONConfig {
    #[serde(rename = "mcpServers")]
    servers: Option<Entries>,
    /// Claude keeps the servers of one folder of the user's under its path.
    projects: Option<BTreeMap<String, ProjectConfig>>,
}

#[derive(Deserialize)]
struct ProjectConfig {
    #[serde(rename = "mcpServers")]
    servers: Option<Entries>,
}

#[derive(Deserialize)]
struct TOMLConfig {
    mcp_servers: Option<Entries>,
}

/// Reads a file of the shape that `.claude.json` and `.mcp.json` have. `folders` are the chat's folder and the ones above
/// it that count. `None` when the text can't be understood.
pub fn own_servers_in_json(text: &str, folders: &[String]) -> Option<Vec<OwnServer>> {
    let config: JSONConfig = serde_json::from_str(text).ok()?;
    let mut servers = own_servers(config.servers);
    for (folder, project) in config.projects.unwrap_or_default() {
        if folders.contains(&folder) {
            servers.extend(own_servers(project.servers));
        }
    }
    Some(servers)
}

/// Reads a file of the shape that `.codex/config.toml` has. `None` when the text can't be understood.
pub fn own_servers_in_toml(text: &str) -> Option<Vec<OwnServer>> {
    let config: TOMLConfig = toml::from_str(text).ok()?;
    Some(own_servers(config.mcp_servers))
}

fn own_servers(entries: Option<Entries>) -> Vec<OwnServer> {
    let entries = entries.unwrap_or_default().into_iter();
    entries
        .map(|(name, entry)| OwnServer {
            name,
            is_on: entry.enabled != Some(false) && entry.disabled != Some(true),
            address: entry
                .url
                .or(entry.server_url)
                .map(|address| comparable_address(&address)),
        })
        .collect()
}

/// One form for every spelling of an address: a small scheme and host, no usual port and no slash at the end.
pub fn comparable_address(address: &str) -> String {
    let address = address.trim();
    let Some((scheme, rest)) = address.split_once("://") else {
        return address.to_string();
    };
    let scheme = scheme.to_ascii_lowercase();
    let end_of_host = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (host, path) = rest.split_at(end_of_host);
    let host = host.to_ascii_lowercase();
    let usual_port = if scheme == "https" { ":443" } else { ":80" };
    let host = host.strip_suffix(usual_port).unwrap_or(&host);
    format!("{scheme}://{host}{}", path.trim_end_matches('/'))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn own(name: &str, address: Option<&str>) -> OwnServer {
        OwnServer {
            name: name.to_string(),
            address: address.map(str::to_string),
            is_on: true,
        }
    }

    #[test]
    fn reads_the_users_servers_and_those_of_the_chats_own_folder() {
        let config = r#"{
            "numStartups": 4,
            "mcpServers": {
                "notes": { "type": "http", "url": "https://Example.com/mcp/", "headers": { "A": "b" } },
                "tides": { "command": "tide-server", "args": ["--port", "4"], "env": { "A": "b" } }
            },
            "projects": {
                "/work/lamps": { "allowedTools": [], "mcpServers": { "lamps": { "url": "http://127.0.0.1:80" } } },
                "/work/bells": { "mcpServers": { "bells": { "command": "bells" } } },
                "/work/ropes": {}
            }
        }"#;
        let folders = ["/work/lamps".to_string(), "/work/ropes".to_string()];
        assert_eq!(
            own_servers_in_json(config, &folders).unwrap(),
            [
                own("notes", Some("https://example.com/mcp")),
                own("tides", None),
                own("lamps", Some("http://127.0.0.1")),
            ]
        );
    }

    #[test]
    fn reads_the_address_under_the_name_that_antigravity_has_for_it() {
        let config = r#"{ "mcpServers": { "notes": { "serverUrl": "https://example.com/mcp" } } }"#;
        let expected = [own("notes", Some("https://example.com/mcp"))];
        assert_eq!(own_servers_in_json(config, &[]).unwrap(), expected);
    }

    #[test]
    fn reads_the_servers_of_a_toml_file() {
        let config = r#"
            model = "made-up"
            [mcp_servers.notes]
            url = "https://example.com/mcp"
            bearer_token_env_var = "NOTES_TOKEN"
            [mcp_servers.tides]
            command = "tide-server"
            enabled = false
            [mcp_servers.tides.env]
            A = "b"
        "#;
        let expected = [
            own("notes", Some("https://example.com/mcp")),
            OwnServer {
                is_on: false,
                ..own("tides", None)
            },
        ];
        assert_eq!(own_servers_in_toml(config).unwrap(), expected);
    }

    #[test]
    fn a_config_with_no_servers_is_not_one_that_can_not_be_read() {
        assert_eq!(own_servers_in_json("{}", &[]), Some(Vec::new()));
        assert_eq!(own_servers_in_json("{ \"mcpServers\": ", &[]), None);
        assert_eq!(own_servers_in_toml(""), Some(Vec::new()));
        assert_eq!(own_servers_in_toml("mcp_servers = ["), None);
    }
}
