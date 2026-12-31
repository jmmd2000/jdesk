//! The user's own list of MCP servers, which jdesk hands to each agent that lacks them.
//!
//! A server can hold tokens. No type here that can hold one has a `Debug`, so none can be printed by mistake.

use std::borrow::Cow;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use ts_rs::TS;

use crate::own_server::{OwnServer, comparable_address};
use crate::secrets::{count_hidden, hide_secrets};
use crate::subagent_tools::SERVER_NAME;

/// A shorter secret can't be told from ordinary text, so it could not be hidden where an agent repeats it.
pub const SHORTEST_SECRET: usize = 8;
const LONGEST_NAME: usize = 64;

/// One MCP server.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct McpServer {
    /// A UUID that the client makes for a new server.
    pub id: String,
    /// Letters, digits, `-` and `_`. No two servers have the same one.
    pub name: String,
    /// False for a server that no agent gets.
    pub is_on: bool,
    pub connection: ServerConnection,
}

/// How an agent reaches a server.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ServerConnection {
    /// The agent starts the server as a program.
    Command {
        command: String,
        arguments: Vec<String>,
        variables: Vec<ServerValue>,
    },
    Http {
        address: String,
        headers: Vec<ServerValue>,
    },
}

/// An environment variable of a command, or a header of an address.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct ServerValue {
    pub name: String,
    /// Null in a reply when the value is secret. Null in `servers.save` keeps the value that the server has.
    pub value: Option<String>,
    pub is_secret: bool,
}

/// A server as the helper keeps it, with its secrets. `for_client` gives what may leave the helper.
#[derive(Clone, Serialize, Deserialize)]
#[serde(transparent)]
pub struct StoredServer(McpServer);

/// Why a server was not saved. The texts name a value and never quote it.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum ServerError {
    #[error("the ID of a server must be from 1 to {LONGEST_NAME} characters long")]
    BadID,
    #[error("a name has only letters, digits, - and _, and at most {LONGEST_NAME} of them")]
    BadName,
    #[error("another server has the name {0}")]
    NameTaken(String),
    #[error("the server has no command")]
    NoCommand,
    #[error("the address must start with http:// or https:// and name a host")]
    BadAddress,
    #[error("the address has a secret in it. Put it in a header")]
    SecretInAddress,
    #[error("the command has a secret in it. Put it in a variable")]
    SecretInCommand,
    #[error("a text has a line break or another control character in it")]
    ControlCharacter,
    #[error("a variable or a header has no name, or a name with a character that it can't have")]
    BadValueName,
    #[error("{0} is there twice")]
    NameTwice(String),
    #[error("{0} has no value")]
    NoValue(String),
    #[error("{0} is too short for a secret, which has at least {SHORTEST_SECRET} characters")]
    ShortSecret(String),
    #[error("{0} looks like a secret, so it has to be marked as one")]
    UnmarkedSecret(String),
}

impl StoredServer {
    /// Checks what a client sent, and takes each value that it left out from the server's `earlier` self in the list.
    pub fn new(sent: McpServer, list: &[StoredServer]) -> Result<StoredServer, ServerError> {
        let mut server = sent;
        server.name = server.name.trim().to_string();
        if server.id.is_empty() || server.id.len() > LONGEST_NAME {
            return Err(ServerError::BadID);
        }
        if !is_name(&server.name) {
            return Err(ServerError::BadName);
        }
        let is_taken = list.iter().any(|other| {
            other.id() != server.id && other.0.name.eq_ignore_ascii_case(&server.name)
        });
        if is_taken || server.name.eq_ignore_ascii_case(SERVER_NAME) {
            return Err(ServerError::NameTaken(server.name));
        }
        let earlier = list.iter().find(|other| other.id() == server.id);
        let earlier = earlier.map(|earlier| &earlier.0.connection);
        match (&mut server.connection, earlier) {
            (
                ServerConnection::Command {
                    command,
                    arguments,
                    variables,
                },
                earlier,
            ) => {
                *command = command.trim().to_string();
                check_command(command, arguments)?;
                let earlier = match earlier {
                    Some(ServerConnection::Command { variables, .. }) => variables.as_slice(),
                    _ => &[],
                };
                let is_name = |name: &str| !name.contains(['=', ' ']);
                complete_values(variables, earlier, is_name)?;
            }
            (ServerConnection::Http { address, headers }, earlier) => {
                *address = address.trim().to_string();
                check_address(address)?;
                let earlier = match earlier {
                    Some(ServerConnection::Http { headers, .. }) => headers.as_slice(),
                    _ => &[],
                };
                complete_values(headers, earlier, is_header_name)?;
            }
        }
        Ok(StoredServer(server))
    }

    /// A server that an agent has in its own config. It is handed over as it is there and is never saved.
    pub fn from_config(name: &str, connection: ServerConnection) -> StoredServer {
        StoredServer(McpServer {
            id: String::new(),
            name: name.to_string(),
            is_on: true,
            connection,
        })
    }

    /// The address, or the command with its arguments, in the form that `UserServer` has it.
    pub fn identity(&self) -> String {
        match &self.0.connection {
            ServerConnection::Http { address, .. } => comparable_address(address),
            ServerConnection::Command {
                command, arguments, ..
            } => std::iter::once(command)
                .chain(arguments)
                .map(String::as_str)
                .collect::<Vec<&str>>()
                .join("\0"),
        }
    }

    pub fn name(&self) -> &str {
        &self.0.name
    }

    pub fn id(&self) -> &str {
        &self.0.id
    }

    /// The server without the text of its secrets.
    pub fn for_client(&self) -> McpServer {
        let mut server = self.0.clone();
        for value in values_mut(&mut server.connection) {
            if value.is_secret {
                value.value = None;
            }
        }
        server
    }

    /// The server as `session/new` names it.
    pub fn to_acp(&self) -> Value {
        let named = |values: &[ServerValue]| -> Vec<Value> {
            values
                .iter()
                .map(|one| json!({ "name": one.name, "value": one.value }))
                .collect()
        };
        match &self.0.connection {
            ServerConnection::Command {
                command,
                arguments,
                variables,
            } => json!({
                "name": self.0.name,
                "command": command,
                "args": arguments,
                "env": named(variables),
            }),
            ServerConnection::Http { address, headers } => json!({
                "type": "http",
                "name": self.0.name,
                "url": address,
                "headers": named(headers),
            }),
        }
    }

    /// Each text that has to be hidden. For a header such as `Bearer abc`, that is also the part after the first word,
    /// because an agent or a server may repeat it alone.
    pub fn secrets(&self) -> Vec<&str> {
        let mut secrets = Vec::new();
        for value in values(&self.0.connection) {
            let Some(text) = value.value.as_deref().filter(|_| value.is_secret) else {
                continue;
            };
            secrets.push(text);
            if let Some((_, rest)) = text.split_once(' ')
                && rest.len() >= SHORTEST_SECRET
            {
                secrets.push(rest);
            }
        }
        secrets
    }
}

/// The servers that are switched on and that the agent does not have by itself. A server is the same one when it has the
/// same name, or the same address under another name.
pub fn lacking<'a>(servers: &'a [StoredServer], own: &[OwnServer]) -> Vec<&'a StoredServer> {
    let is_own = |server: &McpServer| {
        let address = match &server.connection {
            ServerConnection::Http { address, .. } => Some(comparable_address(address)),
            ServerConnection::Command { .. } => None,
        };
        own.iter().any(|own| {
            own.name.eq_ignore_ascii_case(&server.name)
                || (address.is_some() && own.address == address)
        })
    };
    servers
        .iter()
        .filter(|server| server.0.is_on && !is_own(&server.0))
        .collect()
}

/// A line to an agent with only the names of the servers that it hands over. Any other line stays as it is.
pub fn without_server_details(line: &str) -> Cow<'_, str> {
    if !line.contains("\"mcpServers\"") {
        return Cow::Borrowed(line);
    }
    let Ok(mut message) = serde_json::from_str::<Value>(line) else {
        return Cow::Borrowed(line);
    };
    let servers = message.pointer_mut("/params/mcpServers");
    let Some(servers) = servers.and_then(Value::as_array_mut) else {
        return Cow::Borrowed(line);
    };
    for server in servers {
        *server = json!({ "name": server["name"] });
    }
    Cow::Owned(message.to_string())
}

fn values(connection: &ServerConnection) -> &[ServerValue] {
    match connection {
        ServerConnection::Command { variables, .. } => variables,
        ServerConnection::Http { headers, .. } => headers,
    }
}

fn values_mut(connection: &mut ServerConnection) -> &mut [ServerValue] {
    match connection {
        ServerConnection::Command { variables, .. } => variables,
        ServerConnection::Http { headers, .. } => headers,
    }
}

/// The agents take no other characters in a name.
pub(crate) fn is_name(name: &str) -> bool {
    let is_known = |character: char| character.is_ascii_alphanumeric() || "-_".contains(character);
    !name.is_empty() && name.len() <= LONGEST_NAME && name.chars().all(is_known)
}

fn check_command(command: &str, arguments: &[String]) -> Result<(), ServerError> {
    if command.is_empty() {
        return Err(ServerError::NoCommand);
    }
    check_text(command)?;
    for (place, argument) in arguments.iter().enumerate() {
        check_text(argument)?;
        let (name, value) = argument.split_once('=').unwrap_or(("", argument));
        // The value of `--token` can be the argument after it.
        let before = place
            .checked_sub(1)
            .map(|before| arguments[before].as_str());
        let flag = before.filter(|before| before.starts_with('-') && !before.contains('='));
        if looks_secret(name, value) || flag.is_some_and(|flag| looks_secret(flag, argument)) {
            return Err(ServerError::SecretInCommand);
        }
    }
    if looks_secret("", command) {
        return Err(ServerError::SecretInCommand);
    }
    Ok(())
}

fn check_address(address: &str) -> Result<(), ServerError> {
    check_text(address)?;
    let after_scheme = ["http://", "https://"].iter().find_map(|scheme| {
        let start = address.get(..scheme.len())?;
        start
            .eq_ignore_ascii_case(scheme)
            .then(|| &address[scheme.len()..])
    });
    let after_scheme = after_scheme.ok_or(ServerError::BadAddress)?;
    let host = after_scheme.split(['/', '?', '#']).next();
    let host = host.unwrap_or_default();
    if host.contains('@') || count_hidden(&hide_secrets(address)) > 0 {
        return Err(ServerError::SecretInAddress);
    }
    if host.is_empty() || host.starts_with(':') || address.contains(' ') {
        return Err(ServerError::BadAddress);
    }
    Ok(())
}

/// Checks each value, and fills in the ones that were left out.
fn complete_values(
    values: &mut [ServerValue],
    earlier: &[ServerValue],
    is_name: impl Fn(&str) -> bool,
) -> Result<(), ServerError> {
    let mut names: Vec<String> = Vec::new();
    for value in values {
        value.name = value.name.trim().to_string();
        let name = &value.name;
        check_text(name)?;
        if name.is_empty() || !is_name(name) {
            return Err(ServerError::BadValueName);
        }
        if names.contains(name) {
            return Err(ServerError::NameTwice(name.clone()));
        }
        names.push(name.clone());

        if value.value.is_none() {
            let kept = earlier.iter().find(|earlier| earlier.name == *name);
            // A secret that is no longer marked as one would be shown, so its text has to be typed again.
            let kept = kept.filter(|kept| value.is_secret || !kept.is_secret);
            value.value = kept.and_then(|kept| kept.value.clone());
        }
        let Some(text) = &value.value else {
            return Err(ServerError::NoValue(name.clone()));
        };
        check_text(text)?;
        if value.is_secret && text.chars().count() < SHORTEST_SECRET {
            return Err(ServerError::ShortSecret(name.clone()));
        }
        if !value.is_secret && looks_secret(name, text) {
            return Err(ServerError::UnmarkedSecret(name.clone()));
        }
    }
    Ok(())
}

/// A header's name is a token, as HTTP calls it.
fn is_header_name(name: &str) -> bool {
    name.chars()
        .all(|character| character.is_ascii_alphanumeric() || "!#$%&'*+-.^_`|~".contains(character))
}

fn check_text(text: &str) -> Result<(), ServerError> {
    if text.chars().any(char::is_control) {
        return Err(ServerError::ControlCharacter);
    }
    Ok(())
}

/// Whether a text is a secret by its shape or its name. One that starts with `$` names a variable that has the secret.
pub(crate) fn looks_secret(name: &str, value: &str) -> bool {
    value.chars().count() >= SHORTEST_SECRET
        && !value.starts_with('$')
        && count_hidden(&hide_secrets(&format!("{name}={value}"))) > 0
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOKEN: &str = "made-up-value-of-a-header";

    fn value(name: &str, value: Option<&str>, is_secret: bool) -> ServerValue {
        ServerValue {
            name: name.to_string(),
            value: value.map(str::to_string),
            is_secret,
        }
    }

    fn http(id: &str, name: &str, address: &str, headers: Vec<ServerValue>) -> McpServer {
        McpServer {
            id: id.to_string(),
            name: name.to_string(),
            is_on: true,
            connection: ServerConnection::Http {
                address: address.to_string(),
                headers,
            },
        }
    }

    fn command(arguments: &[&str], variables: Vec<ServerValue>) -> McpServer {
        McpServer {
            id: "command".to_string(),
            name: "tides".to_string(),
            is_on: true,
            connection: ServerConnection::Command {
                command: "tide-server".to_string(),
                arguments: arguments.iter().map(|one| (*one).to_string()).collect(),
                variables,
            },
        }
    }

    fn stored(server: McpServer) -> StoredServer {
        match StoredServer::new(server, &[]) {
            Ok(server) => server,
            Err(error) => panic!("{error}"),
        }
    }

    fn error_of(server: McpServer, list: &[StoredServer]) -> Option<ServerError> {
        StoredServer::new(server, list).err()
    }

    fn with_token() -> StoredServer {
        let header = value("Authorization", Some(&format!("Bearer {TOKEN}")), true);
        stored(http(
            "one",
            "notes",
            "https://example.com/mcp",
            vec![header],
        ))
    }

    #[test]
    fn a_client_never_gets_the_text_of_a_secret() {
        let plain = value("X-Team", Some("harbour"), false);
        let secret = value("X-Key", Some(TOKEN), true);
        let server = stored(http(
            "one",
            "notes",
            "https://a.example",
            vec![plain, secret],
        ));
        let ServerConnection::Http { headers, .. } = server.for_client().connection else {
            panic!("another kind");
        };
        assert_eq!(headers[0].value.as_deref(), Some("harbour"));
        assert_eq!(headers[1].value, None);
        assert!(headers[1].is_secret);
    }

    #[test]
    fn a_value_that_is_left_out_stays_what_it_was() {
        let list = [with_token()];
        let left_out = |is_secret| vec![value("Authorization", None, is_secret)];
        let renamed = http("one", "notes-2", "https://example.com/mcp", left_out(true));
        let Ok(saved) = StoredServer::new(renamed, &list) else {
            panic!("it was refused");
        };
        assert_eq!(
            saved.to_acp()["headers"][0]["value"],
            format!("Bearer {TOKEN}")
        );

        // Without its mark, the next reply would show it.
        let no_value = Some(ServerError::NoValue("Authorization".to_string()));
        let shown = http("one", "notes", "https://example.com/mcp", left_out(false));
        assert_eq!(error_of(shown, &list), no_value);
        let other = http("two", "other", "https://example.com/mcp", left_out(true));
        assert_eq!(error_of(other, &list), no_value);
    }

    #[test]
    fn a_secret_goes_only_where_it_can_be_hidden() {
        for arguments in [
            vec!["--api-key", TOKEN],
            vec!["--api-key=abcdefgh1234"],
            vec!["--header", "Authorization: Bearer abcdefgh1234"],
        ] {
            let refused = error_of(command(&arguments, Vec::new()), &[]);
            assert_eq!(refused, Some(ServerError::SecretInCommand), "{arguments:?}");
        }
        for arguments in [
            vec!["--api-key", "${NOTES_KEY}"],
            vec!["--max-tokens", "4000"],
            vec!["--header", "Authorization:${NOTES_KEY}"],
            vec!["-y", "tide-server@1.2.3", "--port=4"],
        ] {
            let refused = error_of(command(&arguments, Vec::new()), &[]);
            assert_eq!(refused, None, "{arguments:?}");
        }
        for address in [
            format!("https://someone:{TOKEN}@example.com/mcp"),
            format!("https://{TOKEN}@example.com/mcp"),
            format!("https://example.com/mcp?api_key={TOKEN}"),
        ] {
            let refused = error_of(http("one", "notes", &address, Vec::new()), &[]);
            assert_eq!(refused, Some(ServerError::SecretInAddress));
        }
        let unmarked = value("NOTES_TOKEN", Some(TOKEN), false);
        assert_eq!(
            error_of(command(&[], vec![unmarked]), &[]),
            Some(ServerError::UnmarkedSecret("NOTES_TOKEN".to_string()))
        );
        let short = value("NOTES_TOKEN", Some("abc"), true);
        assert_eq!(
            error_of(command(&[], vec![short]), &[]),
            Some(ServerError::ShortSecret("NOTES_TOKEN".to_string()))
        );
    }

    #[test]
    fn refuses_what_an_agent_could_not_use() {
        let named = |name: &str| error_of(http("one", name, "https://a.example", Vec::new()), &[]);
        assert_eq!(named("my notes"), Some(ServerError::BadName));
        assert_eq!(named(""), Some(ServerError::BadName));
        for address in [
            "example.com/mcp",
            "ftp://example.com",
            "https://",
            "https://:80/mcp",
        ] {
            let refused = error_of(http("one", "notes", address, Vec::new()), &[]);
            assert_eq!(refused, Some(ServerError::BadAddress), "{address}");
        }
        let twice = || value("PLACE", Some("harbour"), false);
        assert_eq!(
            error_of(command(&[], vec![twice(), twice()]), &[]),
            Some(ServerError::NameTwice("PLACE".to_string()))
        );
        let same_name = http("two", "Notes", "https://b.example", Vec::new());
        assert_eq!(
            error_of(same_name, &[with_token()]),
            Some(ServerError::NameTaken("Notes".to_string()))
        );
    }

    #[test]
    fn an_agent_gets_only_the_servers_that_it_lacks() {
        let own = |name: &str, address: Option<&str>| OwnServer {
            name: name.to_string(),
            address: address.map(comparable_address),
            is_on: true,
        };
        let mut off = http("off", "off", "https://off.example", Vec::new());
        off.is_on = false;
        let servers = [with_token(), stored(command(&[], Vec::new())), stored(off)];
        let names = |own: &[OwnServer]| -> Vec<String> {
            let lacking = lacking(&servers, own);
            lacking.iter().map(|one| one.0.name.clone()).collect()
        };
        assert_eq!(names(&[]), ["notes", "tides"]);
        assert_eq!(names(&[own("Tides", None)]), ["notes"]);
        let same_address = own("my-notes", Some("HTTPS://Example.com:443/mcp/"));
        assert_eq!(names(&[same_address]), ["tides"]);
        let other_address = own("my-notes", Some("https://example.com/other"));
        assert_eq!(names(&[other_address]), ["notes", "tides"]);
    }

    #[test]
    fn a_line_that_hands_servers_over_keeps_only_their_names() {
        let servers = json!([with_token().to_acp()]);
        let line = json!({ "id": 1, "method": "session/new", "params": { "cwd": "/work", "mcpServers": servers } });
        let kept: Value = serde_json::from_str(&without_server_details(&line.to_string())).unwrap();
        let names = json!([{ "name": "notes" }]);
        assert_eq!(
            kept,
            json!({ "id": 1, "method": "session/new", "params": { "cwd": "/work", "mcpServers": names } })
        );
        let prompt = r#"{"id":2,"params":{"prompt":[{"text":"\"mcpServers\" is a key"}]}}"#;
        assert_eq!(without_server_details(prompt), prompt);
    }
}
