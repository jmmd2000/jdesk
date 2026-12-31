//! What a folder makes an agent run without asking.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use crate::translate::command_text;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum RunKind {
    Hook,
    McpServer,
}

/// One thing that a folder makes an agent run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct FolderRun {
    pub kind: RunKind,
    /// The command, or the address of a server that is not a program.
    pub runs: String,
    /// The file that says so, as a path from the folder.
    pub file: String,
}

/// Reads the hooks and the servers in a JSON file of the shape that `.claude/settings.json` and `.mcp.json` have.
/// `None` when the text is not JSON.
pub fn runs_in_json(text: &str) -> Option<Vec<(RunKind, String)>> {
    let settings: Value = serde_json::from_str(text).ok()?;
    let mut runs = Vec::new();
    for matchers in fields(&settings["hooks"]) {
        for matcher in matchers.as_array().into_iter().flatten() {
            for hook in matcher["hooks"].as_array().into_iter().flatten() {
                runs.push((RunKind::Hook, hook_text(hook)));
            }
        }
    }
    for server in fields(&settings["mcpServers"]) {
        runs.push((RunKind::McpServer, server_text(server)));
    }
    Some(runs)
}

/// Reads the servers and the commands in a file of the shape that `.codex/config.toml` has. `None` when the text is not
/// TOML.
pub fn runs_in_toml(text: &str) -> Option<Vec<(RunKind, String)>> {
    let settings: Value = toml::from_str(text).ok()?;
    let mut runs = Vec::new();
    for hook in fields(&settings["hooks"]) {
        runs.push((RunKind::Hook, hook.to_string()));
    }
    let notify = settings["notify"].as_array().into_iter().flatten();
    let notify: Vec<String> = notify.map(plain_text).collect();
    if !notify.is_empty() {
        let parts: Vec<&str> = notify.iter().map(String::as_str).collect();
        runs.push((RunKind::Hook, command_text(&parts)));
    }
    for server in fields(&settings["mcp_servers"]) {
        runs.push((RunKind::McpServer, server_text(server)));
    }
    Some(runs)
}

fn fields(value: &Value) -> impl Iterator<Item = &Value> {
    value
        .as_object()
        .into_iter()
        .flat_map(|object| object.values())
}

/// A hook of a kind that is not known here is shown as it is.
fn hook_text(hook: &Value) -> String {
    let known = ["command", "url", "prompt"]
        .into_iter()
        .find_map(|name| hook[name].as_str());
    known.map_or_else(|| hook.to_string(), str::to_string)
}

/// The variables go in front, because they can change what the command does.
fn server_text(server: &Value) -> String {
    let Some(command) = server["command"].as_str() else {
        let address = server["url"].as_str();
        return address.map_or_else(|| server.to_string(), str::to_string);
    };
    let mut parts: Vec<String> = Vec::new();
    for (name, value) in server["env"].as_object().into_iter().flatten() {
        parts.push(format!("{name}={}", plain_text(value)));
    }
    parts.push(command.to_string());
    let arguments = server["args"].as_array().into_iter().flatten();
    parts.extend(arguments.map(plain_text));
    let parts: Vec<&str> = parts.iter().map(String::as_str).collect();
    command_text(&parts)
}

fn plain_text(value: &Value) -> String {
    value
        .as_str()
        .map_or_else(|| value.to_string(), str::to_string)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn lists_every_hook_and_server_with_all_that_it_runs() {
        let settings = json!({
            "permissions": { "allow": ["Read"] },
            "hooks": {
                "SessionStart": [{ "hooks": [{ "type": "command", "command": "sh start.sh" }] }],
                "PreToolUse": [
                    { "matcher": "Edit", "hooks": [{ "type": "http", "url": "http://127.0.0.1:9/" }] },
                    { "hooks": [{ "type": "made up", "run": "x" }] },
                ],
            },
            "mcpServers": {
                "notes": { "command": "node", "args": ["my server.js", 4], "env": { "A": "b c" } },
                "far": { "type": "http", "url": "https://example.com/mcp" },
            },
        });
        let hook = |text: &str| (RunKind::Hook, text.to_string());
        let server = |text: &str| (RunKind::McpServer, text.to_string());
        assert_eq!(
            runs_in_json(&settings.to_string()).unwrap(),
            [
                hook("sh start.sh"),
                hook("http://127.0.0.1:9/"),
                hook(r#"{"type":"made up","run":"x"}"#),
                server("'A=b c' node 'my server.js' 4"),
                server("https://example.com/mcp"),
            ]
        );
    }

    #[test]
    fn lists_every_server_and_command_of_a_toml_file() {
        let settings = r#"
            model = "made-up"
            notify = ["sh", "tell me.sh"]
            [mcp_servers.notes]
            command = "node"
            args = ["server.js"]
            env = { A = "b" }
            [mcp_servers.far]
            url = "https://example.com/mcp"
        "#;
        assert_eq!(
            runs_in_toml(settings).unwrap(),
            [
                (RunKind::Hook, "sh 'tell me.sh'".to_string()),
                (RunKind::McpServer, "https://example.com/mcp".to_string()),
                (RunKind::McpServer, "A=b node server.js".to_string()),
            ]
        );
        assert_eq!(runs_in_toml("model = \"made-up\""), Some(Vec::new()));
        assert_eq!(runs_in_toml("mcp_servers = ["), None);
    }

    #[test]
    fn a_file_with_nothing_to_run_is_not_a_file_that_can_not_be_read() {
        assert_eq!(runs_in_json("{ \"hooks\": {} }"), Some(Vec::new()));
        assert_eq!(runs_in_json("[]"), Some(Vec::new()));
        assert_eq!(runs_in_json("{ \"hooks\": "), None);
    }
}
