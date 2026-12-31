//! Who may use the API: one-time start tokens, and the sign-in cookie each one is swapped for.
//!
//! Only a hash of a token is kept. A token is 32 random bytes, so its plain SHA-256 can't be guessed from.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use axum::http::{HeaderMap, header};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::error::HelperError;
use crate::log::Log;
use crate::private_file;

const START_TOKEN_LASTS_MILLISECONDS: i64 = 5 * 60 * 1000;
const SIGN_IN_LASTS_SECONDS: i64 = 365 * 24 * 60 * 60;

/// The hash of a token, and when it stops working.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Token {
    hash: String,
    expires_at: i64,
}

pub struct SignIn {
    file: PathBuf,
    tokens: Mutex<Tokens>,
}

struct Tokens {
    /// Kept in memory only: a start address ends with the helper that made it.
    start: Vec<Token>,
    /// Also in the file, so a restart signs nobody out.
    sessions: Vec<Token>,
}

impl SignIn {
    /// Reads the sessions in `file`. A missing file means nobody has signed in yet.
    /// A file that can't be read counts as the same, and the next sign-in replaces it.
    pub fn open(file: &Path, log: &Log) -> SignIn {
        let sessions = read_sessions(file).unwrap_or_else(|error| {
            log.warn(&format!("{error}. Every browser has to sign in again"));
            Vec::new()
        });
        SignIn {
            file: file.to_path_buf(),
            tokens: Mutex::new(Tokens {
                start: Vec::new(),
                sessions,
            }),
        }
    }

    /// Makes a token that works once, within five minutes.
    pub fn new_start_token(&self, now: i64) -> Result<String, HelperError> {
        let token = random_token()?;
        let mut tokens = self.tokens();
        tokens.start.retain(|start| start.expires_at > now);
        tokens.start.push(Token {
            hash: hash(&token),
            expires_at: now + START_TOKEN_LASTS_MILLISECONDS,
        });
        Ok(token)
    }

    /// Swaps a start token for a new session's token. `None` when the start token is unknown, used or too old.
    pub fn use_start_token(&self, token: &str, now: i64) -> Result<Option<String>, HelperError> {
        let mut tokens = self.tokens();
        let used = hash(token);
        let Some(place) = tokens.start.iter().position(|start| start.hash == used) else {
            return Ok(None);
        };
        if tokens.start.remove(place).expires_at <= now {
            return Ok(None);
        }

        let session = random_token()?;
        let mut sessions = tokens.sessions.clone();
        sessions.retain(|session| session.expires_at > now);
        sessions.push(Token {
            hash: hash(&session),
            expires_at: now + SIGN_IN_LASTS_SECONDS * 1000,
        });
        let text = serde_json::to_string(&sessions)
            .map_err(|error| HelperError::io("write", &self.file)(error.into()))?;
        private_file::write(&self.file, &text)?;
        tokens.sessions = sessions;
        Ok(Some(session))
    }

    /// Whether `token` is a session's.
    pub fn knows(&self, token: &str, now: i64) -> bool {
        let hash = hash(token);
        self.tokens()
            .sessions
            .iter()
            .any(|session| session.hash == hash && session.expires_at > now)
    }

    fn tokens(&self) -> MutexGuard<'_, Tokens> {
        self.tokens.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn read_sessions(file: &Path) -> Result<Vec<Token>, HelperError> {
    match fs::read_to_string(file) {
        Ok(text) => serde_json::from_str(&text)
            .map_err(|error| HelperError::io("understand", file)(error.into())),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(HelperError::io("read", file)(error)),
    }
}

/// The port is in the name because a browser sends a cookie to every port of a host.
/// Without it, two copies of jdesk would overwrite each other's.
fn cookie_name(port: u16) -> String {
    format!("jdesk_{port}")
}

/// The `Set-Cookie` header of a sign-in. Scripts can't read the cookie, and other sites can't send it.
pub fn cookie_to_set(port: u16, session: &str) -> String {
    let name = cookie_name(port);
    format!("{name}={session}; Path=/; Max-Age={SIGN_IN_LASTS_SECONDS}; HttpOnly; SameSite=Strict")
}

/// The value of every cookie in the request that has this copy's name. A page on another local port can set one
/// with a longer path, and a browser sends that one first.
pub fn cookie_values(headers: &HeaderMap, port: u16) -> Vec<&str> {
    let name = cookie_name(port);
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|cookies| cookies.to_str().ok())
        .flat_map(|cookies| cookies.split(';'))
        .filter_map(|cookie| cookie.trim().split_once('='))
        .filter(|(found, _)| *found == name)
        .map(|(_, value)| value)
        .collect()
}

fn random_token() -> Result<String, HelperError> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(HelperError::Random)?;
    Ok(hexadecimal(&bytes))
}

fn hash(token: &str) -> String {
    hexadecimal(&Sha256::digest(token))
}

fn hexadecimal(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    use super::*;

    const NOW: i64 = 1_800_000_000_000;

    fn open(directory: &Path) -> SignIn {
        let log = Log::open(directory, 1024 * 1024).unwrap();
        SignIn::open(&directory.join("sessions.json"), &log)
    }

    #[test]
    fn a_start_token_works_once() {
        let directory = tempfile::tempdir().unwrap();
        let sign_in = open(directory.path());
        let start = sign_in.new_start_token(NOW).unwrap();

        assert_eq!(sign_in.use_start_token("made up", NOW).unwrap(), None);
        let session = sign_in.use_start_token(&start, NOW).unwrap().unwrap();
        assert!(sign_in.knows(&session, NOW));
        assert!(!sign_in.knows(&start, NOW));
        assert_eq!(sign_in.use_start_token(&start, NOW).unwrap(), None);
    }

    #[test]
    fn tokens_stop_working_when_their_time_is_up() {
        let directory = tempfile::tempdir().unwrap();
        let sign_in = open(directory.path());

        let late = sign_in.new_start_token(NOW).unwrap();
        let after = NOW + START_TOKEN_LASTS_MILLISECONDS;
        assert_eq!(sign_in.use_start_token(&late, after).unwrap(), None);

        let start = sign_in.new_start_token(NOW).unwrap();
        let session = sign_in.use_start_token(&start, NOW).unwrap().unwrap();
        let last_moment = NOW + SIGN_IN_LASTS_SECONDS * 1000 - 1;
        assert!(sign_in.knows(&session, last_moment));
        assert!(!sign_in.knows(&session, last_moment + 1));
    }

    #[test]
    fn a_restart_keeps_every_session_and_the_file_holds_no_token() {
        let directory = tempfile::tempdir().unwrap();
        let file = directory.path().join("sessions.json");
        let first_run = open(directory.path());
        let sign_in_once = || {
            let start = first_run.new_start_token(NOW).unwrap();
            first_run.use_start_token(&start, NOW).unwrap().unwrap()
        };
        let sessions = [sign_in_once(), sign_in_once()];

        let second_run = open(directory.path());
        let text = fs::read_to_string(&file).unwrap();
        for session in &sessions {
            assert!(second_run.knows(session, NOW));
            assert!(!text.contains(session));
            assert!(text.contains(&hash(session)));
        }
        let mode = fs::metadata(&file).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }

    #[test]
    fn a_broken_file_means_nobody_is_signed_in_and_the_next_sign_in_replaces_it() {
        let directory = tempfile::tempdir().unwrap();
        for broken in ["", "[{\"hash\":", "\0\0\0\0"] {
            fs::write(directory.path().join("sessions.json"), broken).unwrap();
            let sign_in = open(directory.path());
            let log = fs::read_to_string(directory.path().join("helper.log")).unwrap();
            assert!(log.contains("sign in again"), "the log: {log}");

            let start = sign_in.new_start_token(NOW).unwrap();
            let session = sign_in.use_start_token(&start, NOW).unwrap().unwrap();
            assert!(open(directory.path()).knows(&session, NOW));
            fs::remove_file(directory.path().join("helper.log")).unwrap();
        }
    }

    #[test]
    fn hashes_with_sha_256() {
        // From: printf %s abc | sha256sum
        let expected = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        assert_eq!(hash("abc"), expected);
    }

    #[test]
    fn finds_its_own_cookie_among_others() {
        let mut headers = HeaderMap::new();
        headers.append("cookie", "theme=dark; jdesk_4821=dev".parse().unwrap());
        headers.append("cookie", "jdesk_4820=daily; a=b=c".parse().unwrap());
        assert_eq!(cookie_values(&headers, 4820), ["daily"]);
        assert_eq!(cookie_values(&headers, 4821), ["dev"]);
        assert!(cookie_values(&headers, 482).is_empty());
    }
}
