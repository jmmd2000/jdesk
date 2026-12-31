//! A call to a tool of jdesk's own MCP server, over a plain connection.

use std::error::Error;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;

use serde_json::{Value, json};

/// Gives the text that the tool answers with. `servers` are the ones that came with the session, and `arguments` is JSON.
pub fn call(servers: &Value, tool: &str, arguments: &str) -> Result<String, Box<dyn Error>> {
    let mut servers = servers.as_array().into_iter().flatten();
    let own = servers
        .find(|server| server["name"] == "jdesk")
        .ok_or("there is no server jdesk")?;
    let address = own["url"].as_str().unwrap_or_default();
    let (host, path) = address
        .strip_prefix("http://")
        .and_then(|rest| rest.split_once('/'))
        .ok_or("the address is not one of HTTP")?;
    let arguments: Value = serde_json::from_str(arguments)?;
    let params = json!({ "name": tool, "arguments": arguments });
    let body = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": params });
    let body = body.to_string();
    let token = own["headers"][0]["value"].as_str().unwrap_or_default();
    let mut connection = TcpStream::connect(host)?;
    write!(
        connection,
        "POST /{path} HTTP/1.1\r\nHost: {host}\r\nAuthorization: {token}\r\nContent-Type: application/json\r\n\
         Connection: close\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    )?;
    for line in BufReader::new(connection).lines() {
        let line = line?;
        if let Some(message) = line.strip_prefix("data: ") {
            let message: Value = serde_json::from_str(message)?;
            let text = message["result"]["content"][0]["text"].as_str();
            return Ok(text.unwrap_or_default().to_string());
        }
    }
    Err("the server gave no answer".into())
}
