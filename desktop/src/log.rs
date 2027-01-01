//! What the window writes down, in `window.log`. Someone who looks into a problem may read it, so it has no address and no
//! user's name.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::panic;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock, PoisonError};

use time::OffsetDateTime;

const NAME: &str = "window.log";
const OLDER_NAME: &str = "window.log.1";
const LIMIT_BYTES: u64 = 5 * 1024 * 1024;
/// The folders whose next part is a user's name, in Windows and in WSL.
const USER_FOLDERS: [&str; 2] = [":\\Users\\", "/home/"];

static LOG: OnceLock<Log> = OnceLock::new();

struct Log {
    folder: PathBuf,
    limit: u64,
    file: Mutex<File>,
}

/// Opens the log of this program, and has a crash written to it.
pub fn open(folder: &Path) -> io::Result<()> {
    let log = Log::open(folder, LIMIT_BYTES)?;
    // It is open already when it is opened twice.
    let _ = LOG.set(log);
    let usual = panic::take_hook();
    panic::set_hook(Box::new(move |details| {
        let place = details.location().map(ToString::to_string);
        note(&format!("crashed at {}", place.unwrap_or_default()));
        usual(details);
    }));
    Ok(())
}

/// Adds a line. Nothing is written before the log is open, and a failure to write stops nothing.
pub fn note(text: &str) {
    if let Some(log) = LOG.get() {
        let _ = log.write(text);
    }
}

impl Log {
    fn open(folder: &Path, limit: u64) -> io::Result<Log> {
        fs::create_dir_all(folder)?;
        Ok(Log {
            folder: folder.to_path_buf(),
            limit,
            file: Mutex::new(open_for_append(folder)?),
        })
    }

    /// A file that is full takes the place of the older one.
    fn write(&self, text: &str) -> io::Result<()> {
        let mut file = self.file.lock().unwrap_or_else(PoisonError::into_inner);
        if file.metadata()?.len() >= self.limit {
            fs::rename(self.folder.join(NAME), self.folder.join(OLDER_NAME))?;
            *file = open_for_append(&self.folder)?;
        }
        let text = without_names(text).replace(['\r', '\n'], " ");
        writeln!(file, "{} {text}", now_text())
    }
}

fn open_for_append(folder: &Path) -> io::Result<File> {
    let file = folder.join(NAME);
    OpenOptions::new().create(true).append(true).open(file)
}

fn now_text() -> String {
    let now = OffsetDateTime::now_utc();
    format!(
        "{}T{:02}:{:02}:{:02}.{:03}Z",
        now.date(),
        now.hour(),
        now.minute(),
        now.second(),
        now.millisecond()
    )
}

/// Takes out the addresses, which can sign a browser in, and the names of users.
fn without_names(text: &str) -> String {
    let words = text.split(' ').map(|word| {
        if word.contains("://") {
            "(an address)"
        } else {
            word
        }
    });
    let mut text = words.collect::<Vec<_>>().join(" ");
    for folder in USER_FOLDERS {
        text = without_user(&text, folder);
    }
    text
}

fn without_user(text: &str, folder: &str) -> String {
    let mut parts = text.split(folder);
    let mut cleaned = parts.next().unwrap_or_default().to_string();
    for part in parts {
        // A name in Windows can have a space, so a space ends it only when no separator does.
        let end = part.find(['\\', '/']).or(part.find(' '));
        cleaned.push_str(folder);
        cleaned.push('~');
        cleaned.push_str(&part[end.unwrap_or(part.len())..]);
    }
    cleaned
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_full_log_becomes_the_older_one() {
        let folder = std::env::temp_dir().join(format!("jdesk-log-test-{}", std::process::id()));
        let log = Log::open(&folder, 100).unwrap();
        for number in 0..9 {
            log.write(&format!("line number {number}\nof many"))
                .unwrap();
        }
        let current = fs::read_to_string(folder.join(NAME)).unwrap();
        let older = fs::read_to_string(folder.join(OLDER_NAME)).unwrap();
        fs::remove_dir_all(&folder).unwrap();
        assert!(current.ends_with("line number 8 of many\n"), "{current}");
        assert!(current.len() < 200 && older.len() < 200);
    }

    #[test]
    fn a_line_has_no_address_and_no_name_of_a_user() {
        for (text, expected) in [
            (
                "can't open http://127.0.0.1:4820/start?token=0a now",
                "can't open (an address) now",
            ),
            (
                r"C:\Users\Some One\x.exe is gone",
                r"C:\Users\~\x.exe is gone",
            ),
            ("/home/someone/.local", "/home/~/.local"),
            ("/home/someone is gone", "/home/~ is gone"),
        ] {
            assert_eq!(without_names(text), expected);
        }
    }
}
