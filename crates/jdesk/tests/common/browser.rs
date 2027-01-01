//! A running helper, and a client that uses it the way a browser does.

// Each file of tests uses its own part of this.
#![allow(dead_code)]

use std::fs;
use std::io::{BufRead, BufReader, ErrorKind, Read, Write};
use std::net::TcpStream;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::process::{Child, Stdio};
use std::time::Duration;

use jdesk_core::api::API_VERSION;
use serde_json::{Value, json};
use tungstenite::client::IntoClientRequest;
use tungstenite::{Error, Message, WebSocket};

use crate::common::{command, port, stop, wait_for_log};

pub const PAGE: &str = "<html><script>start()</script></html>";

/// A running helper with a data folder and a built interface of its own.
pub struct Helper {
    pub parent: tempfile::TempDir,
    pub process: Option<Child>,
    pub port: u16,
    /// Settings beyond the usual ones, by name.
    pub settings: Vec<(&'static str, String)>,
}

impl Helper {
    pub fn start() -> Helper {
        Helper::start_with(Vec::new())
    }

    pub fn start_with(settings: Vec<(&'static str, String)>) -> Helper {
        let parent = tempfile::tempdir().unwrap();
        let interface = parent.path().join("interface/_app/immutable");
        fs::create_dir_all(&interface).unwrap();
        fs::write(interface.join("start.js"), "start()").unwrap();
        fs::write(parent.path().join("interface/index.html"), PAGE).unwrap();
        fs::write(parent.path().join("secret.txt"), "secret").unwrap();
        let mut helper = Helper {
            parent,
            process: None,
            port: 0,
            settings,
        };
        helper.run();
        helper
    }

    pub fn data(&self) -> PathBuf {
        self.parent.path().join("jdesk_test")
    }

    /// Starts the process, on the same port as the last time if there was one.
    pub fn run(&mut self) {
        let _ = fs::remove_dir_all(self.data().join("logs"));
        let process = command(&self.data())
            .arg("serve")
            .env("JDESK_PORT", self.port.to_string())
            .env("JDESK_INTERFACE", self.parent.path().join("interface"))
            .envs(self.settings.iter().map(|(name, value)| (name, value)))
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        self.process = Some(process);
        wait_for_log(&self.data(), "ready");
        self.port = port(&self.data());
    }

    pub fn restart(&mut self) {
        self.stop();
        self.run();
    }

    pub fn stop(&mut self) {
        assert!(stop(self.process.take().unwrap(), "-TERM").success());
    }

    /// Ends the process as a crash does.
    pub fn kill(&mut self) {
        stop(self.process.take().unwrap(), "-KILL");
    }

    /// Runs `jdesk open` and returns the path of the address it prints.
    pub fn start_path(&self) -> String {
        let output = command(&self.data()).arg("open").output().unwrap();
        assert!(output.status.success());
        let address = String::from_utf8(output.stdout).unwrap();
        let own = format!("http://127.0.0.1:{}", self.port);
        address.trim().strip_prefix(&own).unwrap().to_string()
    }

    pub fn sign_in(&self) -> SignIn {
        let reply = self.get(&self.start_path(), &[]);
        assert_eq!(reply.status, 303);
        let cookie = reply.header("set-cookie").unwrap();
        let location = reply.header("location").unwrap();
        SignIn {
            cookie: cookie.split(';').next().unwrap().to_string(),
            page_secret: location.strip_prefix("/#page_secret=").unwrap().to_string(),
        }
    }

    pub fn get(&self, path: &str, headers: &[(&str, &str)]) -> HTTPReply {
        self.request("GET", path, headers)
    }

    /// Sends the helper's own `Host`, unless `headers` has another.
    pub fn request(&self, method: &str, path: &str, headers: &[(&str, &str)]) -> HTTPReply {
        send(self.port, method, path, headers, None)
    }

    /// Uploads a file as the interface does.
    pub fn upload(&self, sign_in: &SignIn, bytes: &[u8]) -> HTTPReply {
        let origin = self.origin();
        let headers = [
            ("Cookie", sign_in.cookie.as_str()),
            ("Origin", &origin),
            ("X-Page-Secret", &sign_in.page_secret),
        ];
        send(self.port, "POST", "/content", &headers, Some(bytes))
    }

    /// Opens the WebSocket with the given headers. Gives the HTTP status when the helper refuses.
    pub fn try_connect(&self, headers: &[(&'static str, &str)]) -> Result<Client, u16> {
        let own_host = format!("127.0.0.1:{}", self.port);
        let mut request = format!("ws://{own_host}/api")
            .into_client_request()
            .unwrap();
        for (name, value) in headers {
            request.headers_mut().insert(*name, value.parse().unwrap());
        }
        let stream = TcpStream::connect(&own_host).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(10)))
            .unwrap();
        match tungstenite::client(request, stream) {
            Ok((socket, _)) => Ok(Client { socket, last_id: 0 }),
            Err(tungstenite::HandshakeError::Failure(Error::Http(reply))) => {
                Err(reply.status().as_u16())
            }
            Err(error) => panic!("the handshake failed: {error}"),
        }
    }

    pub fn origin(&self) -> String {
        format!("http://127.0.0.1:{}", self.port)
    }

    /// A signed-in client that has said hello.
    pub fn connect(&self) -> Client {
        let sign_in = self.sign_in();
        let mut client = self
            .try_connect(&[("cookie", &sign_in.cookie), ("origin", &self.origin())])
            .unwrap();
        client.result("hello", sign_in.hello());
        client
    }

    /// Writes rows through the helper's own writer, as one write, and returns the change number.
    pub fn write(&self, patches: &[Value]) -> i64 {
        let mut stream = UnixStream::connect(self.data().join("helper.sock")).unwrap();
        writeln!(stream, "{}", json!({ "Write": patches })).unwrap();
        let mut reply = String::new();
        BufReader::new(stream).read_line(&mut reply).unwrap();
        let reply: Value = serde_json::from_str(&reply).unwrap();
        reply["Done"].as_i64().unwrap_or_else(|| panic!("{reply}"))
    }
}

impl Drop for Helper {
    fn drop(&mut self) {
        if let Some(mut process) = self.process.take() {
            let _ = process.kill();
            let _ = process.wait();
        }
    }
}

/// Sends one HTTP request to a port of this computer. It has that port's `Host`, unless `headers` has another.
pub fn send(
    port: u16,
    method: &str,
    path: &str,
    headers: &[(&str, &str)],
    body: Option<&[u8]>,
) -> HTTPReply {
    let own_host = format!("127.0.0.1:{port}");
    let mut text = format!("{method} {path} HTTP/1.1\r\nConnection: close\r\n");
    if !headers.iter().any(|(name, _)| *name == "Host") {
        text.push_str(&format!("Host: {own_host}\r\n"));
    }
    if let Some(body) = body {
        text.push_str(&format!("Content-Length: {}\r\n", body.len()));
    }
    for (name, value) in headers {
        text.push_str(&format!("{name}: {value}\r\n"));
    }
    let mut stream = TcpStream::connect(&own_host).unwrap();
    write!(stream, "{text}\r\n").unwrap();
    // The helper may answer and close before it has read a body that it refuses.
    let _ = stream.write_all(body.unwrap_or_default());
    let mut reply = Vec::new();
    let _ = stream.read_to_end(&mut reply);
    let end_of_head = reply
        .windows(4)
        .position(|window| window == b"\r\n\r\n")
        .unwrap();
    let head = String::from_utf8(reply[..end_of_head].to_vec()).unwrap();
    let bytes = reply[end_of_head + 4..].to_vec();
    HTTPReply {
        status: head.split(' ').nth(1).unwrap().parse().unwrap(),
        head,
        body: String::from_utf8_lossy(&bytes).into_owned(),
        bytes,
    }
}

/// What a browser holds after a sign-in.
pub struct SignIn {
    /// The `Cookie` header's value.
    pub cookie: String,
    pub page_secret: String,
}

impl SignIn {
    pub fn hello(&self) -> Value {
        json!({ "api_version": API_VERSION, "page_secret": self.page_secret })
    }
}

pub struct HTTPReply {
    pub status: u16,
    pub head: String,
    pub body: String,
    pub bytes: Vec<u8>,
}

impl HTTPReply {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.head
            .lines()
            .filter_map(|line| line.split_once(": "))
            .find(|(found, _)| found.eq_ignore_ascii_case(name))
            .map(|(_, value)| value)
    }
}

pub struct Client {
    pub socket: WebSocket<TcpStream>,
    pub last_id: i64,
}

impl Client {
    /// The next message. `None` when the helper has closed the socket.
    pub fn next(&mut self) -> Option<Value> {
        loop {
            match self.socket.read() {
                Ok(Message::Text(text)) => return Some(serde_json::from_str(&text).unwrap()),
                Ok(Message::Close(_)) | Err(Error::ConnectionClosed) => return None,
                // Linux ends a read that has a time limit when the process is paused and goes on.
                Err(Error::Io(problem)) if problem.kind() == ErrorKind::Interrupted => {}
                other => panic!("neither a message nor a close: {other:?}"),
            }
        }
    }

    pub fn next_with_method(&mut self, method: &str) -> Value {
        loop {
            let message = self.next().unwrap();
            if message["method"] == method {
                return message;
            }
        }
    }

    /// Sends a request and returns its reply, passing over the helper's own messages.
    pub fn ask(&mut self, method: &str, params: Value) -> Value {
        self.ask_and_hear(method, params).0
    }

    /// Sends a request and returns its reply, with the rows of every `changed` that came before it.
    pub fn ask_and_hear(&mut self, method: &str, params: Value) -> (Value, Vec<Value>) {
        self.send(method, params);
        let mut rows = Vec::new();
        loop {
            let message = self.next().unwrap();
            if message["id"] == self.last_id {
                return (message, rows);
            }
            if message["method"] == "changed" {
                rows.extend(message["params"]["rows"].as_array().unwrap().clone());
            }
        }
    }

    fn send(&mut self, method: &str, params: Value) {
        self.last_id += 1;
        let request =
            json!({ "jsonrpc": "2.0", "id": self.last_id, "method": method, "params": params });
        self.socket
            .send(Message::text(request.to_string()))
            .unwrap();
    }

    /// Sends one request twice before either is answered, and returns both results.
    pub fn results_of_two(&mut self, method: &str, params: Value) -> [Value; 2] {
        self.send(method, params.clone());
        self.send(method, params);
        let ids = [self.last_id - 1, self.last_id];
        let mut results = [Value::Null, Value::Null];
        while results.iter().any(Value::is_null) {
            let message = self.next().unwrap();
            assert!(message["error"].is_null(), "{method} failed: {message}");
            if let Some(place) = ids.iter().position(|id| message["id"] == *id) {
                results[place] = message["result"].clone();
            }
        }
        results
    }

    pub fn result(&mut self, method: &str, params: Value) -> Value {
        let reply = self.ask(method, params);
        assert!(reply["error"].is_null(), "{method} failed: {reply}");
        reply["result"].clone()
    }
}
