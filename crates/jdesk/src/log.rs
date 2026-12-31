//! The helper's own log. It never holds chat text.

use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::clock;
use crate::error::HelperError;

/// One line per event, in `helper.log`. When the file reaches the size limit it becomes `helper.log.1`,
/// replacing the last one, so the two together never pass twice the limit.
pub struct Log {
    path: PathBuf,
    limit: u64,
    file: Mutex<File>,
}

impl Log {
    pub fn open(directory: &Path, limit: u64) -> Result<Log, HelperError> {
        let path = directory.join("helper.log");
        let file = open_for_append(&path)?;
        Ok(Log {
            path,
            limit,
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

    /// A failure to write the log is printed and otherwise ignored: the log must never stop the helper.
    fn write(&self, level: &str, message: &str) {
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
        }
        file.write_all(line.as_bytes())
            .map_err(HelperError::io("write", &self.path))
    }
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
