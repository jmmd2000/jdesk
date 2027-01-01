//! What the window asks of Windows: to run a program, to try a port and to wait.

use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::thread;
use std::time::{Duration, Instant};

/// A program with no window of its own, such as `wsl.exe`, would otherwise open a terminal.
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
/// The first command also starts WSL, which can take a while after Windows has started.
const RUN_LIMIT: Duration = Duration::from_secs(60);
/// How long the setup may print nothing. A slow connection still prints how far it is.
const QUIET_LIMIT: Duration = Duration::from_secs(5 * 60);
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
    #[error("it gave no answer in {} seconds", .0.as_secs())]
    TooSlow(Duration),
    #[error(transparent)]
    Failed(#[from] io::Error),
}

pub trait Computer {
    /// Runs a program of Windows and waits for it. The arguments go as a list, with no shell between.
    fn run(&self, program: &str, arguments: &[&str]) -> Result<Output, RunError>;
    /// The same for a program that can take minutes, with `input` for it to read. `on_line` gets each line that it prints as
    /// it comes. It fails when nothing is printed for five minutes.
    fn run_long(
        &self,
        program: &str,
        arguments: &[&str],
        input: &[u8],
        on_line: &mut dyn FnMut(&str),
    ) -> Result<Output, RunError>;
    /// Whether WSL is installed. Windows has a wsl.exe that only installs it.
    fn has_wsl(&self) -> bool;
    /// Whether a web server answers on this port of `127.0.0.1`.
    fn answers(&self, port: u16) -> bool;
    /// Waits before the next try.
    fn pause(&self);
}

pub struct Windows;

/// A WSL session that stays open until it is dropped, or until this program ends in any way. WSL stops a distro
/// 15 seconds after its last session, whatever services run in it.
pub struct Session {
    child: Child,
}

impl Session {
    pub fn open() -> io::Result<Session> {
        // `cat` ends when its input closes, and Windows closes the pipe when this program is gone.
        let child = Command::new(system_program("wsl.exe"))
            .args(["--exec", "/bin/cat"])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()?;
        Ok(Session { child })
    }

    /// False after `wsl --shutdown`.
    pub fn is_open(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }
}

impl Computer for Windows {
    fn run(&self, program: &str, arguments: &[&str]) -> Result<Output, RunError> {
        let mut child = start(program, arguments, Stdio::null())?;

        // The programs print a few lines at most, which fit in the pipes, so none of them waits to be read.
        let deadline = Instant::now() + RUN_LIMIT;
        while child.try_wait()?.is_none() {
            if Instant::now() >= deadline {
                child.kill()?;
                return Err(RunError::TooSlow(RUN_LIMIT));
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

    fn run_long(
        &self,
        program: &str,
        arguments: &[&str],
        input: &[u8],
        on_line: &mut dyn FnMut(&str),
    ) -> Result<Output, RunError> {
        let mut child = start(program, arguments, Stdio::piped())?;
        let (tell, lines) = channel();
        if let Some(printed) = child.stdout.take() {
            tell_lines(printed, tell.clone(), Printed::Text);
        }
        if let Some(errors) = child.stderr.take() {
            tell_lines(errors, tell, Printed::Error);
        }
        // On a thread of its own, because the program can print before it has read everything.
        let writing = child.stdin.take();
        thread::scope(|scope| {
            scope.spawn(move || {
                // A program that ends before it has read everything says why itself.
                let _ = writing.map(|mut writing| writing.write_all(input));
            });
            follow(&mut child, &lines, on_line)
        })
    }

    fn has_wsl(&self) -> bool {
        let programs =
            std::env::var_os("ProgramFiles").unwrap_or_else(|| r"C:\Program Files".into());
        PathBuf::from(programs).join(r"WSL\wsl.exe").is_file()
    }

    fn answers(&self, port: u16) -> bool {
        asks_for_health(port).is_ok_and(|reply| reply.starts_with(b"HTTP/1.1 "))
    }

    fn pause(&self) {
        thread::sleep(PAUSE);
    }
}

fn start(program: &str, arguments: &[&str], input: Stdio) -> Result<Child, RunError> {
    Command::new(system_program(program))
        .args(arguments)
        // Without it, wsl.exe prints its own messages in UTF-16.
        .env("WSL_UTF8", "1")
        .stdin(input)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|error| match error.kind() {
            io::ErrorKind::NotFound => RunError::Missing,
            _ => RunError::Failed(error),
        })
}

/// A line of what a program prints.
enum Printed {
    Text(String),
    Error(String),
}

/// Sends each line on until the program closes its end.
fn tell_lines(
    from: impl Read + Send + 'static,
    to: Sender<Printed>,
    kind: impl Fn(String) -> Printed + Send + 'static,
) {
    thread::spawn(move || {
        for line in BufReader::new(from).split(b'\n') {
            let Ok(line) = line else { return };
            let text = String::from_utf8_lossy(&line).trim_end().to_string();
            if to.send(kind(text)).is_err() {
                return;
            }
        }
    });
}

/// Collects what the program prints until it has ended.
fn follow(
    child: &mut Child,
    lines: &Receiver<Printed>,
    on_line: &mut dyn FnMut(&str),
) -> Result<Output, RunError> {
    let mut output = Output::default();
    let mut last_news = Instant::now();
    loop {
        match lines.recv_timeout(LOOK_EVERY) {
            Ok(line) => {
                last_news = Instant::now();
                let (text, all) = match &line {
                    Printed::Text(text) => (text, &mut output.printed),
                    Printed::Error(text) => (text, &mut output.errors),
                };
                all.push_str(text);
                all.push('\n');
                on_line(text);
            }
            Err(RecvTimeoutError::Disconnected) => break,
            // A program that it has started can keep the pipes open.
            Err(RecvTimeoutError::Timeout) if child.try_wait()?.is_some() => break,
            Err(RecvTimeoutError::Timeout) if last_news.elapsed() >= QUIET_LIMIT => {
                child.kill()?;
                return Err(RunError::TooSlow(QUIET_LIMIT));
            }
            Err(RecvTimeoutError::Timeout) => {}
        }
    }
    output.code = child.wait()?.code();
    Ok(output)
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

    /// It needs WSL, which a runner of GitHub lacks.
    #[test]
    #[ignore = "it opens a WSL session"]
    fn a_session_is_open_until_it_is_dropped() {
        let mut session = Session::open().unwrap();
        thread::sleep(Duration::from_secs(3));
        assert!(session.is_open());
        drop(session.child.stdin.take());
        assert!(session.child.wait().unwrap().success());
    }

    #[test]
    fn a_long_program_reads_its_input_and_gives_each_line_as_it_comes() {
        let input: Vec<u8> = b"0123456789abcdef".repeat(100_000);
        let started = Instant::now();
        let mut lines = Vec::new();
        let command = "echo first& ping -n 3 127.0.0.1 >nul& echo last& echo wrong 1>&2& exit 14";
        let output = Windows
            .run_long("cmd.exe", &["/d", "/c", command], &input, &mut |line| {
                lines.push((line.trim().to_string(), started.elapsed()));
            })
            .unwrap();
        assert_eq!(output.code, Some(14));
        assert_eq!(output.printed.replace(' ', ""), "first\nlast\n");
        assert_eq!(output.errors.trim(), "wrong");
        assert_eq!(lines[0].0, "first");
        assert!(lines[1].1 - lines[0].1 > Duration::from_secs(1));

        // `sort` prints only once it has read everything.
        let sorted = Windows
            .run_long("sort.exe", &[], b"two\r\none\r\n", &mut |_| {})
            .unwrap();
        assert_eq!(sorted.printed, "one\ntwo\n");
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
