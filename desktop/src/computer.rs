//! What the window asks of Windows: to run a program, to try a port and to wait.

use std::io::{self, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

/// A program with no window of its own, such as `wsl.exe`, would otherwise open a terminal.
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
/// The first command also starts WSL, which can take a while after Windows has started.
const RUN_LIMIT: Duration = Duration::from_secs(60);
const LOOK_EVERY: Duration = Duration::from_millis(50);
const PORT_LIMIT: Duration = Duration::from_secs(2);
const PAUSE: Duration = Duration::from_secs(1);

#[derive(Debug, Clone, Default)]
pub struct Output {
    /// `None` when Windows gives no code.
    pub code: Option<i32>,
    pub printed: String,
    pub errors: String,
}

#[derive(Debug, thiserror::Error)]
pub enum RunError {
    #[error("Windows has no such program")]
    Missing,
    #[error("it gave no answer in {} seconds", RUN_LIMIT.as_secs())]
    TooSlow,
    #[error(transparent)]
    Failed(#[from] io::Error),
}

pub trait Computer {
    /// Runs a program of Windows and waits for it. The arguments go as a list, with no shell between.
    fn run(&self, program: &str, arguments: &[&str]) -> Result<Output, RunError>;
    /// Whether a web server answers on this port of `127.0.0.1`.
    fn answers(&self, port: u16) -> bool;
    /// Waits before the next try.
    fn pause(&self);
}

pub struct Windows;

impl Computer for Windows {
    fn run(&self, program: &str, arguments: &[&str]) -> Result<Output, RunError> {
        let mut child = Command::new(system_program(program))
            .args(arguments)
            // Without it, wsl.exe prints its own messages in UTF-16.
            .env("WSL_UTF8", "1")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|error| match error.kind() {
                io::ErrorKind::NotFound => RunError::Missing,
                _ => RunError::Failed(error),
            })?;

        // The programs print a few lines at most, which fit in the pipes, so none of them waits to be read.
        let deadline = Instant::now() + RUN_LIMIT;
        while child.try_wait()?.is_none() {
            if Instant::now() >= deadline {
                child.kill()?;
                return Err(RunError::TooSlow);
            }
            thread::sleep(LOOK_EVERY);
        }
        let output = child.wait_with_output()?;
        Ok(Output {
            code: output.status.code(),
            printed: String::from_utf8_lossy(&output.stdout).into_owned(),
            errors: String::from_utf8_lossy(&output.stderr).into_owned(),
        })
    }

    fn answers(&self, port: u16) -> bool {
        asks_for_health(port).is_ok_and(|reply| reply.starts_with(b"HTTP/1.1 "))
    }

    fn pause(&self) {
        thread::sleep(PAUSE);
    }
}

/// The program in Windows' own folder, so that one of the same name elsewhere is never run.
fn system_program(name: &str) -> PathBuf {
    let windows = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
    PathBuf::from(windows).join("System32").join(name)
}

fn asks_for_health(port: u16) -> io::Result<[u8; 9]> {
    let address = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    let mut stream = TcpStream::connect_timeout(&address, PORT_LIMIT)?;
    stream.set_read_timeout(Some(PORT_LIMIT))?;
    let request = format!("GET /health HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n\r\n");
    stream.write_all(request.as_bytes())?;
    let mut start = [0; 9];
    stream.read_exact(&mut start)?;
    Ok(start)
}

#[cfg(test)]
mod tests {
    use std::net::TcpListener;

    use super::*;

    #[test]
    fn a_program_gives_its_code_and_both_texts() {
        let output = Windows
            .run("cmd.exe", &["/d", "/c", "echo one& echo two 1>&2& exit 3"])
            .unwrap();
        assert_eq!(output.code, Some(3));
        assert_eq!(output.printed.trim(), "one");
        assert_eq!(output.errors.trim(), "two");
    }

    #[test]
    fn a_program_that_is_not_there_is_missing() {
        let result = Windows.run("no-such-program.exe", &[]);
        assert!(matches!(result, Err(RunError::Missing)));
    }

    #[test]
    fn only_a_web_server_answers() {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = thread::spawn(move || {
            for reply in ["HTTP/1.1 200 OK\r\n\r\n", "something else"] {
                let (mut stream, _) = listener.accept().unwrap();
                let mut request = [0; 256];
                assert!(stream.read(&mut request).unwrap() > 0);
                stream.write_all(reply.as_bytes()).unwrap();
            }
        });
        assert!(Windows.answers(port));
        assert!(!Windows.answers(port));
        server.join().unwrap();
        assert!(!Windows.answers(port));
    }
}
