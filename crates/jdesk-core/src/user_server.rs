//! Reads the MCP servers in an agent's own config in full, so that jdesk can hand one to another agent.
//!
//! What is read here can hold keys, so no type that has some of it has a `Debug`, and none can be saved.

use std::collections::{BTreeMap, HashMap};
use std::net::Ipv4Addr;

use serde::Deserialize;
use serde_json::Value;

use crate::mcp_server::{
    SHORTEST_SECRET, ServerConnection, ServerValue, StoredServer, is_name, looks_secret,
};
use crate::own_server::comparable_address;

/// A piece of text this long, with letters and digits in it, is taken for a key.
const SHORTEST_KEY_PIECE: usize = 12;

/// A server that the user has set up in an agent.
pub struct UserServer {
    pub name: String,
    /// The address, or the command with its arguments. Two servers with the same one are the same server. `None` for an
    /// entry that can't be understood.
    pub identity: Option<String>,
    pub setup: Result<ReadServer, Obstacle>,
}

/// A server that can be handed to another agent.
pub struct ReadServer {
    pub server: StoredServer,
    /// Each text that has to be hidden where an agent repeats it, the address included.
    pub secrets: Vec<String>,
}

/// Why no other agent can get a server.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Obstacle {
    /// The agent has signed in to it through the browser, so there is no key in the config.
    NeedsSignIn,
    /// The config names an environment variable that is not set.
    MissingVariable,
    /// It has something that can't be handed over, such as another kind of connection or a working folder.
    Unsupported,
}

#[derive(Deserialize)]
struct Config {
    #[serde(alias = "mcpServers", alias = "mcp_servers")]
    servers: Option<BTreeMap<String, Value>>,
}

/// An entry with the fields of all three agents.
#[derive(Deserialize)]
struct Entry {
    #[serde(rename = "type")]
    kind: Option<String>,
    command: Option<String>,
    #[serde(default, rename = "args")]
    arguments: Vec<String>,
    #[serde(default, rename = "env")]
    variables: BTreeMap<String, String>,
    /// The variables of the environment that Codex passes on.
    #[serde(default, rename = "env_vars")]
    passed_variables: Vec<String>,
    #[serde(rename = "cwd")]
    folder: Option<String>,
    #[serde(alias = "serverUrl")]
    url: Option<String>,
    #[serde(default, alias = "http_headers")]
    headers: BTreeMap<String, String>,
    /// Headers of Codex, each with the name of the variable that has its value.
    #[serde(default, rename = "env_http_headers")]
    headers_from_variables: BTreeMap<String, String>,
    #[serde(rename = "bearer_token_env_var")]
    token_variable: Option<String>,
    /// A program that makes the headers.
    #[serde(rename = "headersHelper", alias = "http_headers_helper")]
    headers_program: Option<Value>,
    oauth: Option<Value>,
    /// How Codex signs in when it is not with OAuth.
    auth: Option<String>,
    /// How Antigravity does.
    #[serde(rename = "authProviderType")]
    sign_in_provider: Option<String>,
}

/// Reads the user's servers in a file of the shape that `.claude.json` has. `None` when the text can't be understood.
pub fn user_servers_in_json(
    text: &str,
    environment: &HashMap<String, String>,
) -> Option<Vec<UserServer>> {
    let config: Config = serde_json::from_str(text).ok()?;
    Some(user_servers(config, environment, true))
}

/// Reads those in a file of the shape that `.codex/config.toml` has. `${NAME}` stands for nothing else there.
pub fn user_servers_in_toml(
    text: &str,
    environment: &HashMap<String, String>,
) -> Option<Vec<UserServer>> {
    let config: Config = toml::from_str(text).ok()?;
    Some(user_servers(config, environment, false))
}

fn user_servers(
    config: Config,
    environment: &HashMap<String, String>,
    has_references: bool,
) -> Vec<UserServer> {
    let entries = config.servers.unwrap_or_default().into_iter();
    entries
        .map(|(name, entry)| {
            let reading = Reading {
                environment,
                has_references,
                secrets: Vec::new(),
            };
            user_server(name, entry, reading)
        })
        .collect()
}

fn user_server(name: String, entry: Value, reading: Reading) -> UserServer {
    let Ok(entry) = serde_json::from_value::<Entry>(entry) else {
        return UserServer {
            name,
            identity: None,
            setup: Err(Obstacle::Unsupported),
        };
    };
    let identity = identity(&entry, &reading);
    let setup = if is_name(&name) {
        reading.read(&name, entry)
    } else {
        Err(Obstacle::Unsupported)
    };
    UserServer {
        name,
        identity,
        setup,
    }
}

fn identity(entry: &Entry, reading: &Reading) -> Option<String> {
    let mut reading = reading.clone();
    let mut filled_in = |text: &str| {
        let filled_in = reading.fill_in(text, &entry.variables);
        filled_in.unwrap_or_else(|_| text.to_string())
    };
    if let Some(command) = &entry.command {
        let words = std::iter::once(command).chain(&entry.arguments);
        let words: Vec<String> = words.map(|word| filled_in(word)).collect();
        return Some(words.join("\0"));
    }
    let address = entry.url.as_deref()?;
    Some(comparable_address(&filled_in(address)))
}

/// The reading of one server.
#[derive(Clone)]
struct Reading<'a> {
    environment: &'a HashMap<String, String>,
    /// Whether `${NAME}` in a text stands for a variable.
    has_references: bool,
    secrets: Vec<String>,
}

impl Reading<'_> {
    fn read(mut self, name: &str, entry: Entry) -> Result<ReadServer, Obstacle> {
        let connection = match (&entry.command, &entry.url) {
            (Some(command), _) => self.command(command, &entry)?,
            (None, Some(address)) => self.http(address, &entry)?,
            (None, None) => return Err(Obstacle::Unsupported),
        };
        Ok(ReadServer {
            server: StoredServer::from_config(name, connection),
            secrets: self.secrets,
        })
    }

    fn command(&mut self, command: &str, entry: &Entry) -> Result<ServerConnection, Obstacle> {
        let is_known_kind = matches!(entry.kind.as_deref(), None | Some("stdio"));
        if !is_known_kind || entry.folder.is_some() {
            return Err(Obstacle::Unsupported);
        }
        let command = self.fill_in(command, &entry.variables)?;
        let mut arguments: Vec<String> = Vec::new();
        for argument in &entry.arguments {
            let argument = self.fill_in(argument, &entry.variables)?;
            // The value of `--token` can be the argument after it.
            let flag = arguments.last().filter(|before| before.starts_with('-'));
            let flag = flag.map_or("", String::as_str);
            let (name, value) = argument.split_once(['=', ':']).unwrap_or((flag, &argument));
            if looks_secret(name, value) || looks_secret("", &argument) || has_key_piece(&argument)
            {
                self.hide(&argument);
            }
            arguments.push(argument);
        }

        let mut variables = Vec::new();
        for (name, text) in &entry.variables {
            let text = self.fill_in(text, &BTreeMap::new())?;
            variables.push(self.value(name, text));
        }
        for name in &entry.passed_variables {
            // Codex passes over one that is not set.
            if let Some(text) = self.environment.get(name) {
                variables.push(self.value(name, text.clone()));
            }
        }
        Ok(ServerConnection::Command {
            command,
            arguments,
            variables,
        })
    }

    fn http(&mut self, address: &str, entry: &Entry) -> Result<ServerConnection, Obstacle> {
        let kind = entry.kind.as_deref();
        let is_known_kind = matches!(kind, None | Some("http" | "streamable-http"));
        if !is_known_kind || entry.headers_program.is_some() {
            return Err(Obstacle::Unsupported);
        }
        let signs_in = entry.oauth.is_some()
            || entry.sign_in_provider.is_some()
            || entry.auth.as_deref().is_some_and(|auth| auth != "oauth");
        if signs_in {
            return Err(Obstacle::NeedsSignIn);
        }

        let address = self.fill_in(address, &BTreeMap::new())?;
        let mut headers = Vec::new();
        for (name, text) in &entry.headers {
            let text = self.fill_in(text, &BTreeMap::new())?;
            headers.push(self.value(name, text));
        }
        for (name, variable) in &entry.headers_from_variables {
            let text = self.variable(variable)?;
            headers.push(self.value(name, text));
        }
        if let Some(variable) = &entry.token_variable {
            let token = self.variable(variable)?;
            headers.push(self.value("Authorization", format!("Bearer {token}")));
        }

        let has_key = headers.iter().any(|header| {
            let text = header.value.as_deref().unwrap_or_default();
            !is_ordinary(&header.name, text)
        });
        // No config says that an agent signs in to a server, because each does so when the server asks for it.
        if !has_key && !has_key_in_address(&address) && is_on_the_internet(&address) {
            return Err(Obstacle::NeedsSignIn);
        }
        self.hide_address(&address);
        Ok(ServerConnection::Http { address, headers })
    }

    fn variable(&self, name: &str) -> Result<String, Obstacle> {
        let text = self.environment.get(name).cloned();
        text.ok_or(Obstacle::MissingVariable)
    }

    /// The text with the value of each variable in the place of `${NAME}` or `${NAME:-usual}`. One that is only among
    /// the server's own variables stays as it is, because the server fills it in itself.
    fn fill_in(
        &mut self,
        text: &str,
        own_variables: &BTreeMap<String, String>,
    ) -> Result<String, Obstacle> {
        if !self.has_references {
            return Ok(text.to_string());
        }
        let mut filled_in = String::new();
        let mut rest = text;
        while let Some((before, after)) = rest.split_once("${") {
            let Some((reference, after)) = after.split_once('}') else {
                break;
            };
            filled_in.push_str(before);
            rest = after;
            let (name, usual) = match reference.split_once(":-") {
                Some((name, usual)) => (name, Some(usual)),
                None => (reference, None),
            };
            match self.environment.get(name).map(String::as_str).or(usual) {
                Some(value) => {
                    filled_in.push_str(value);
                    if !is_ordinary(name, value) {
                        self.hide(value);
                    }
                }
                None if own_variables.contains_key(name) => {
                    filled_in.push_str(&format!("${{{reference}}}"));
                }
                None => return Err(Obstacle::MissingVariable),
            }
        }
        filled_in.push_str(rest);
        Ok(filled_in)
    }

    /// A header or a variable of the server.
    fn value(&mut self, name: &str, text: String) -> ServerValue {
        let is_secret = !is_ordinary(name, &text);
        if is_secret {
            self.hide(&text);
            if text.contains("://") {
                self.hide_address(&text);
            }
        }
        ServerValue {
            name: name.to_string(),
            value: Some(text),
            is_secret,
        }
    }

    /// Has the text hidden, and what is left of it without a first word such as `Bearer` or `--key=`. An agent or a
    /// server may repeat that alone.
    fn hide(&mut self, text: &str) {
        let after = |mark| text.split_once(mark).map(|(_, rest): (&str, &str)| rest);
        let parts = [Some(text), after(' '), after('='), after(':')];
        for part in parts.into_iter().flatten().map(str::trim) {
            if part.chars().count() >= SHORTEST_SECRET {
                self.secrets.push(part.to_string());
            }
        }
    }

    /// Has the address hidden, and each part of it that can be a key by itself.
    fn hide_address(&mut self, address: &str) {
        self.hide(address);
        let after_scheme = address.split_once("://").map_or(address, |(_, rest)| rest);
        let (before_query, query) = after_scheme.split_once('?').unwrap_or((after_scheme, ""));
        if let Some((sign_in, _)) = before_query.rsplit_once('@') {
            self.hide(sign_in);
        }
        for pair in query.split('&') {
            self.hide(pair);
        }
        for piece in before_query.split('/').filter(|one| has_key_piece(one)) {
            self.hide(piece);
        }
    }
}

/// Whether a header or a variable is plainly no secret. Any other one is taken for a secret, so what is hidden can be a
/// little too much. A text such as `production` or a path would be hidden all over a chat.
fn is_ordinary(name: &str, text: &str) -> bool {
    const SECRET_NAMES: [&str; 8] = [
        "auth",
        "key",
        "token",
        "secret",
        "pass",
        "cookie",
        "credential",
        "session",
    ];
    let name = name.to_ascii_lowercase();
    if SECRET_NAMES.iter().any(|part| name.contains(part)) || looks_secret(&name, text) {
        return false;
    }
    let is_path = ["/", "~/", "./", "../"]
        .iter()
        .any(|start| text.starts_with(start));
    let is_plain_address = text.contains("://") && !has_key_in_address(text);
    let has_digit = text.chars().any(|character| character.is_ascii_digit());
    is_path || is_plain_address || text.parse::<f64>().is_ok() || !has_digit
}

fn has_key_in_address(address: &str) -> bool {
    let after_scheme = address.split_once("://").map_or(address, |(_, rest)| rest);
    let path = after_scheme.split_once('/').map_or("", |(_, path)| path);
    after_scheme.contains(['@', '?']) || has_key_piece(path)
}

/// Whether a text has a long piece of letters and digits in it, as a key does and a word or a version does not.
fn has_key_piece(text: &str) -> bool {
    text.split(|character: char| !character.is_ascii_alphanumeric())
        .filter(|piece| piece.len() >= SHORTEST_KEY_PIECE)
        .any(|piece| {
            let digits = piece.chars().filter(char::is_ascii_digit).count();
            digits > 0 && digits < piece.len()
        })
}

/// False for an address on this PC or in a network of the user's own.
fn is_on_the_internet(address: &str) -> bool {
    const OWN_ENDINGS: [&str; 5] = [".localhost", ".local", ".lan", ".internal", ".ts.net"];
    let address = comparable_address(address);
    let after_scheme = address.split_once("://").map_or("", |(_, rest)| rest);
    let host = after_scheme.split(['/', '?', '#']).next();
    let host = host.unwrap_or_default();
    // An IPv6 address has its own brackets.
    if host.starts_with('[') {
        return !["[::1]", "[fc", "[fd", "[fe80"]
            .iter()
            .any(|start| host.starts_with(start));
    }
    let host = host.split(':').next().unwrap_or_default();
    if let Ok(host) = host.parse::<Ipv4Addr>() {
        let [first, second, ..] = host.octets();
        // Tailscale gives out the last of these ranges.
        let is_shared_range = first == 100 && (64..128).contains(&second);
        return !(host.is_loopback() || host.is_private() || is_shared_range);
    }
    host.contains('.') && !OWN_ENDINGS.iter().any(|ending| host.ends_with(ending))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    /// Made up, and put together here so that no line of this file looks like a secret.
    fn key() -> String {
        ["lantern", "4417", "harbour"].concat()
    }

    fn environment() -> HashMap<String, String> {
        HashMap::from([
            ("NOTES_KEY".to_string(), key()),
            ("PLACE".to_string(), "pier".to_string()),
        ])
    }

    fn in_json(entry: Value) -> UserServer {
        let config = json!({ "numStartups": 4, "mcpServers": { "notes": entry } });
        let servers = user_servers_in_json(&config.to_string(), &environment());
        servers.unwrap().remove(0)
    }

    fn in_toml(entry: &str) -> UserServer {
        let config = format!("model = \"made-up\"\n[mcp_servers.notes]\n{entry}");
        let servers = user_servers_in_toml(&config, &environment());
        servers.unwrap().remove(0)
    }

    fn obstacle(server: &UserServer) -> Option<Obstacle> {
        server.setup.as_ref().err().copied()
    }

    /// The server as an agent gets it, and what is hidden of it.
    fn handed(server: UserServer) -> (Value, Vec<String>) {
        match server.setup {
            Ok(read) => (read.server.to_acp(), read.secrets),
            Err(obstacle) => panic!("{obstacle:?}"),
        }
    }

    #[test]
    fn a_key_is_found_wherever_an_agent_keeps_it() {
        let key = key();
        let bearer = format!("Bearer {key}");
        let address = "https://notes.example/mcp";
        let from_agents = [
            in_json(
                json!({ "type": "http", "url": address, "headers": { "Authorization": bearer } }),
            ),
            in_json(json!({ "serverUrl": address, "headers": { "Authorization": bearer } })),
            in_json(
                json!({ "type": "http", "url": address, "headers": { "Authorization": "Bearer ${NOTES_KEY}" } }),
            ),
            in_toml(&format!(
                "url = \"{address}\"\nbearer_token_env_var = \"NOTES_KEY\""
            )),
            in_toml(&format!(
                "url = \"{address}\"\nhttp_headers = {{ Authorization = \"{bearer}\" }}"
            )),
        ];
        for server in from_agents {
            assert_eq!(server.identity.as_deref(), Some(address));
            let (handed, secrets) = handed(server);
            let headers = json!([{ "name": "Authorization", "value": bearer }]);
            let expected =
                json!({ "type": "http", "name": "notes", "url": address, "headers": headers });
            assert_eq!(handed, expected);
            for secret in [address, &bearer, &key] {
                assert!(secrets.iter().any(|one| one == secret));
            }
        }
        let other_header =
            format!("url = \"{address}\"\nenv_http_headers = {{ X-Key = \"NOTES_KEY\" }}");
        let (handed, _) = handed(in_toml(&other_header));
        assert_eq!(
            handed["headers"],
            json!([{ "name": "X-Key", "value": key }])
        );
    }

    #[test]
    fn a_command_keeps_its_arguments_and_variables() {
        let key = key();
        let server = in_json(json!({
            "command": "npx",
            "args": ["-y", "notes@1.2.3", "--place=${PLACE}", "--deep", "${DEPTH:-4}", "--header", "X-Key:${OWN_KEY}"],
            "env": { "OWN_KEY": "${NOTES_KEY}", "NODE_ENV": "production", "FOLDER": "/srv/notes2", "DATA": format!("postgres://me:{key}@db/notes") },
        }));
        let (handed, secrets) = handed(server);
        // The server itself fills in the last one.
        assert_eq!(
            handed["args"],
            json!([
                "-y",
                "notes@1.2.3",
                "--place=pier",
                "--deep",
                "4",
                "--header",
                "X-Key:${OWN_KEY}"
            ])
        );
        let variables = handed["env"].as_array().unwrap();
        assert!(variables.contains(&json!({ "name": "OWN_KEY", "value": key })));
        assert!(secrets.contains(&key));
        for ordinary in ["production", "/srv/notes2", "notes@1.2.3"] {
            assert!(!secrets.iter().any(|secret| secret == ordinary));
        }

        let passed =
            "command = \"notes\"\nargs = [\"${PLACE}\"]\nenv_vars = [\"NOTES_KEY\", \"NOT_SET\"]";
        let (handed, _) = self::handed(in_toml(passed));
        assert_eq!(handed["args"], json!(["${PLACE}"]));
        assert_eq!(
            handed["env"],
            json!([{ "name": "NOTES_KEY", "value": key }])
        );
    }

    #[test]
    fn a_key_among_the_arguments_or_in_the_address_is_hidden() {
        let key = key();
        for arguments in [
            json!(["--api-key", key]),
            json!([format!("--api-key={key}")]),
            json!(["--header", format!("Authorization:Bearer {key}")]),
            json!([key]),
            json!(["-k", "${NOTES_KEY}"]),
        ] {
            let (_, secrets) = handed(in_json(json!({ "command": "notes", "args": arguments })));
            assert!(secrets.contains(&key), "{arguments}");
        }
        for address in [
            format!("https://notes.example/mcp?key={key}"),
            format!("https://notes.example/{key}/mcp"),
            format!("https://me:{key}@notes.example/mcp"),
        ] {
            let (_, secrets) = handed(in_json(json!({ "type": "http", "url": address })));
            assert!(secrets.contains(&key), "{address}");
        }
    }

    #[test]
    fn a_server_that_has_no_key_on_the_internet_needs_its_own_sign_in() {
        let of = |address: &str| obstacle(&in_json(json!({ "type": "http", "url": address })));
        for address in [
            "https://notes.example/mcp",
            "https://8.8.8.8/mcp",
            "https://[2001:db8::1]/mcp",
        ] {
            assert_eq!(of(address), Some(Obstacle::NeedsSignIn), "{address}");
        }
        for address in [
            "http://localhost:4000/mcp",
            "http://127.0.0.1:4000",
            "http://192.168.1.4/mcp",
            "http://100.90.1.2/mcp",
            "http://[::1]:4000/mcp",
            "http://shed/mcp",
            "https://shed.made-up.ts.net/mcp",
        ] {
            assert_eq!(of(address), None, "{address}");
        }
        let told = [
            json!({ "url": "http://localhost/mcp", "oauth": { "clientId": "made-up" } }),
            json!({ "serverUrl": "https://notes.example", "authProviderType": "google_credentials", "headers": { "X-Key": key() } }),
            json!({ "url": "https://notes.example", "headers": { "X-Team": "harbour" } }),
        ];
        for entry in told {
            let found = obstacle(&in_json(entry.clone()));
            assert_eq!(found, Some(Obstacle::NeedsSignIn), "{entry}");
        }
    }

    #[test]
    fn what_can_not_be_handed_over_says_why() {
        let address = "https://notes.example/mcp";
        for (entry, expected) in [
            (
                json!({ "type": "sse", "url": address, "headers": { "X-Key": key() } }),
                Obstacle::Unsupported,
            ),
            (
                json!({ "type": "http", "url": address, "headersHelper": "make-headers" }),
                Obstacle::Unsupported,
            ),
            (
                json!({ "command": "notes", "cwd": "/srv" }),
                Obstacle::Unsupported,
            ),
            (json!({ "command": 4 }), Obstacle::Unsupported),
            (json!({}), Obstacle::Unsupported),
            (
                json!({ "command": "notes", "env": { "A": "${NOT_SET}" } }),
                Obstacle::MissingVariable,
            ),
            (
                json!({ "type": "http", "url": address, "headers": { "X-Key": "${NOT_SET}" } }),
                Obstacle::MissingVariable,
            ),
        ] {
            assert_eq!(obstacle(&in_json(entry.clone())), Some(expected), "{entry}");
        }
        let no_token = format!("url = \"{address}\"\nbearer_token_env_var = \"NOT_SET\"");
        assert_eq!(
            obstacle(&in_toml(&no_token)),
            Some(Obstacle::MissingVariable)
        );
        let named = r#"{ "mcpServers": { "my notes": { "command": "notes" } } }"#;
        let servers = user_servers_in_json(named, &environment()).unwrap();
        assert_eq!(obstacle(&servers[0]), Some(Obstacle::Unsupported));
    }

    #[test]
    fn a_config_with_no_servers_is_not_one_that_can_not_be_read() {
        let none = HashMap::new();
        let count = |servers: Option<Vec<UserServer>>| servers.map(|servers| servers.len());
        assert_eq!(count(user_servers_in_json("{}", &none)), Some(0));
        assert_eq!(
            count(user_servers_in_json("{ \"mcpServers\": ", &none)),
            None
        );
        assert_eq!(count(user_servers_in_toml("", &none)), Some(0));
        assert_eq!(count(user_servers_in_toml("mcp_servers = [", &none)), None);
    }
}
