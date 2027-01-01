//! The helper's own log. It never holds chat text, a title, or a file or folder of the user's.

use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::clock;
use crate::error::HelperError;
use crate::log_words::{Hidden, LogWords};

/// Starts each file and each run. The lines before the first one of a file can be of an older jdesk, which named folders.
pub const FIRST_WORDS: &str = " info the log of jdesk ";

/// One line per event, in `helper.log`. When the file reaches the size limit it becomes `helper.log.1`,
/// replacing the last one, so the two together never pass twice the limit.
pub struct Log {
    path: PathBuf,
    /// The data folder.
    data: PathBuf,
    limit: u64,
    hidden: Hidden,
    file: Mutex<File>,
}

impl Log {
    pub fn open(directory: &Path, limit: u64) -> Result<Log, HelperError> {
        let path = directory.join("helper.log");
        let mut file = open_for_append(&path)?;
        write_first_line(&mut file, &path)?;
        Ok(Log {
            data: directory.parent().unwrap_or(directory).to_path_buf(),
            path,
            limit,
            hidden: Hidden::read(),
            file: Mutex::new(file),
        })
    }

    pub fn info(&self, message: &str) {
        self.write("info", message);
    }

    pub fn warn(&self, message: &str) {
        self.write("warn", message);
    }

    pub fn error(&self, message: &str) {
        self.write("error", message);
    }

    /// A warning with its reason, without what the reason says of the user's files and chats.
    pub fn trouble(&self, what: &str, reason: &impl LogWords) {
        self.warn(&format!("{what}: {}", reason.log_words(&self.data)));
    }

    /// An error with its reason, as in `trouble`.
    pub fn failure(&self, what: &str, reason: &impl LogWords) {
        self.error(&format!("{what}: {}", reason.log_words(&self.data)));
    }

    /// A failure to write the log is printed and otherwise ignored: the log must never stop the helper.
    fn write(&self, level: &str, message: &str) {
        let message = self.hidden.hide(message);
        let line = format!("{} {level} {message}\n", clock::now_text());
        eprint!("{line}");

        let Ok(mut file) = self.file.lock() else {
            return;
        };
        if let Err(error) = self.write_line(&mut file, &line) {
            eprintln!("jdesk: could not write the log: {error}");
        }
    }

    fn write_line(&self, file: &mut File, line: &str) -> Result<(), HelperError> {
        let size = file
            .metadata()
            .map_err(HelperError::io("read the size of", &self.path))?
            .len();
        if size >= self.limit {
            let older = self.path.with_extension("log.1");
            fs::rename(&self.path, &older).map_err(HelperError::io("rename", &self.path))?;
            *file = open_for_append(&self.path)?;
            write_first_line(file, &self.path)?;
        }
        file.write_all(line.as_bytes())
            .map_err(HelperError::io("write", &self.path))
    }
}

fn write_first_line(file: &mut File, path: &Path) -> Result<(), HelperError> {
    let version = env!("JDESK_VERSION");
    let line = format!("{}{FIRST_WORDS}{version}\n", clock::now_text());
    file.write_all(line.as_bytes())
        .map_err(HelperError::io("write", path))
}

fn open_for_append(path: &Path) -> Result<File, HelperError> {
    OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .map_err(HelperError::io("open", path))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starts_a_new_file_at_the_size_limit() {
        let directory = tempfile::tempdir().unwrap();
        let log = Log::open(directory.path(), 200).unwrap();
        for number in 0..20 {
            log.info(&format!("line number {number}"));
        }

        let current = fs::read_to_string(directory.path().join("helper.log")).unwrap();
        let older = fs::read_to_string(directory.path().join("helper.log.1")).unwrap();
        assert!(
            current.len() < 300,
            "the current file is {} bytes",
            current.len()
        );
        assert!(older.len() < 300, "the older file is {} bytes", older.len());
        assert!(current.ends_with("line number 19\n"));
    }
}
