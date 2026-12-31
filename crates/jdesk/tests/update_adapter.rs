//! Runs `scripts/update-adapter` in a made-up repo, with packages from a server of the test's own.

// The lint allows `unwrap` in tests, but it can't tell that the helper functions here are test code.
#![allow(clippy::unwrap_used)]

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::Arc;
use std::thread;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};
use sha2::{Digest, Sha512};

const PACKAGE: &str = "@agentclientprotocol/claude-agent-acp";
/// The versions on the server. The last one came out too short a time ago.
const VERSIONS: [(&str, &str); 4] = [
    ("1.0.0", "2020-01-01T00:00:00.000Z"),
    ("1.1.0", "2020-02-01T00:00:00.000Z"),
    ("1.2.0", "2020-03-01T00:00:00.000Z"),
    ("1.3.0", "2999-01-01T00:00:00.000Z"),
];

/// Stands in for the tests against the real Claude. They fail with version 1.2.0.
const TESTS: &str = r#"
version=$(node -p "require('./adapters/node_modules/@agentclientprotocol/claude-agent-acp/package.json').version")
echo "$version" >> tested
[ "$version" != 1.2.0 ]
"#;

fn tarball(folder: &Path, version: &str) -> Vec<u8> {
    let package = folder.join(version).join("package");
    fs::create_dir_all(&package).unwrap();
    let manifest = json!({ "name": PACKAGE, "version": version });
    fs::write(package.join("package.json"), manifest.to_string()).unwrap();
    let file = folder.join(format!("{version}.tgz"));
    let made = Command::new("tar")
        .arg("-czf")
        .arg(&file)
        .arg("-C")
        .arg(folder.join(version))
        .arg("package")
        .status();
    assert!(made.unwrap().success());
    fs::read(file).unwrap()
}

/// Answers a request for the package's list of versions, and one for the file of a version.
fn answer(mut stream: TcpStream, port: u16, tarballs: &[(&str, Vec<u8>)]) {
    let mut reader = BufReader::new(stream.try_clone().unwrap());
    let mut request = String::new();
    reader.read_line(&mut request).unwrap();
    loop {
        let mut header = String::new();
        if reader.read_line(&mut header).unwrap() == 0 || header == "\r\n" {
            break;
        }
    }
    let path = request.split(' ').nth(1).unwrap_or_default();
    let file = tarballs
        .iter()
        .find(|(version, _)| path.ends_with(&format!("/{version}.tgz")));
    let body = match file {
        Some((_, bytes)) => bytes.clone(),
        None => {
            let mut list = json!({
                "name": PACKAGE, "dist-tags": { "latest": "1.0.0" }, "versions": {},
                "time": VERSIONS.iter().map(|(version, time)| (version.to_string(), json!(time))).collect::<serde_json::Map<String, Value>>(),
            });
            for (version, bytes) in tarballs {
                let hash = STANDARD.encode(Sha512::digest(bytes));
                list["versions"][version] = json!({ "name": PACKAGE, "version": version, "dist": {
                    "tarball": format!("http://127.0.0.1:{port}/{version}.tgz"),
                    "integrity": format!("sha512-{hash}"),
                }});
            }
            list.to_string().into_bytes()
        }
    };
    let head = format!(
        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    // The client may have gone.
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(&body);
}

struct Repo {
    parent: tempfile::TempDir,
}

impl Repo {
    fn new() -> Repo {
        let parent = tempfile::tempdir().unwrap();
        let tarballs: Vec<(&str, Vec<u8>)> = VERSIONS
            .iter()
            .map(|(version, _)| (*version, tarball(&parent.path().join("server"), version)))
            .collect();
        let tarballs = Arc::new(tarballs);
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let tarballs = Arc::clone(&tarballs);
                thread::spawn(move || answer(stream, port, &tarballs));
            }
        });

        let repo = Repo { parent };
        for folder in ["repo/adapters", "repo/scripts", "home"] {
            fs::create_dir_all(repo.path(folder)).unwrap();
        }
        let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/update-adapter");
        fs::copy(script, repo.path("repo/scripts/update-adapter")).unwrap();
        let write = |file: &str, text: &str| fs::write(repo.path(file), text).unwrap();
        let registry = format!("registry=http://127.0.0.1:{port}/\n");
        write("repo/.npmrc", &registry);
        write("repo/tests.sh", TESTS);
        write(
            "repo/package.json",
            r#"{ "name": "made-up", "private": true, "scripts": { "test:claude": "sh tests.sh" } }"#,
        );
        write(
            "repo/pnpm-workspace.yaml",
            "packages:\n  - adapters\nminimumReleaseAge: 1440\n",
        );
        let adapters =
            json!({ "name": "adapters", "private": true, "dependencies": { PACKAGE: "1.0.0" } });
        write("repo/adapters/package.json", &adapters.to_string());
        let installed = repo.command("pnpm").arg("install").output().unwrap();
        assert!(installed.status.success(), "{}", text(&installed));
        repo
    }

    fn path(&self, relative: &str) -> PathBuf {
        self.parent.path().join(relative)
    }

    /// A command that knows nothing of this PC's user and their settings.
    fn command(&self, program: &str) -> Command {
        let mut command = Command::new(program);
        command
            .current_dir(self.path("repo"))
            .env_clear()
            .env("PATH", std::env::var_os("PATH").unwrap())
            .env("HOME", self.path("home"))
            .env("CI", "true");
        command
    }

    fn update(&self, arguments: &[&str]) -> Output {
        let mut command = self.command("sh");
        command.arg("scripts/update-adapter").args(arguments);
        command.output().unwrap()
    }

    /// The version that is pinned, and the one that is installed.
    fn versions(&self) -> (Value, Value) {
        let read = |file: &str| -> Value {
            serde_json::from_str(&fs::read_to_string(self.path(file)).unwrap()).unwrap()
        };
        let pinned = read("repo/adapters/package.json")["dependencies"][PACKAGE].clone();
        let installed = format!("repo/adapters/node_modules/{PACKAGE}/package.json");
        (pinned, read(&installed)["version"].clone())
    }

    fn tested(&self) -> String {
        fs::read_to_string(self.path("repo/tested")).unwrap_or_default()
    }
}

fn text(output: &Output) -> String {
    let error = String::from_utf8_lossy(&output.stderr);
    format!("{}{error}", String::from_utf8_lossy(&output.stdout))
}

#[test]
fn an_adapter_moves_only_to_a_version_that_passes_its_tests() {
    let repo = Repo::new();
    let both = |version: &str| (json!(version), json!(version));
    assert_eq!(repo.versions(), both("1.0.0"));

    let failed = repo.update(&["claude", "1.2.0"]);
    assert!(!failed.status.success());
    assert_eq!(repo.versions(), both("1.0.0"), "{}", text(&failed));
    assert_eq!(repo.tested(), "1.2.0\n");

    let passed = repo.update(&["claude", "1.1.0"]);
    assert!(passed.status.success(), "{}", text(&passed));
    assert_eq!(repo.versions(), both("1.1.0"));
    assert_eq!(repo.tested(), "1.2.0\n1.1.0\n");

    let back = repo.update(&["back"]);
    assert!(back.status.success(), "{}", text(&back));
    assert_eq!(repo.versions(), both("1.0.0"));
}

#[test]
fn a_version_that_is_too_new_or_not_exact_is_not_tried() {
    let repo = Repo::new();
    for version in ["1.3.0", "latest", "^1.1.0", ""] {
        let refused = repo.update(&["claude", version]);
        assert!(!refused.status.success(), "{version} was taken");
    }
    assert_eq!(repo.versions(), (json!("1.0.0"), json!("1.0.0")));
    assert_eq!(repo.tested(), "");
}
