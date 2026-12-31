//! The raw lines of a chat, one append-only file for each segment.
//!
//! A segment's lines are in up to two files. `<segment>.jsonl` takes new lines. When the chat sleeps they move to the
//! end of `<segment>.jsonl.zst`, so a chat that wakes again adds to a trace without unpacking it.

use std::fs::{self, File, OpenOptions};
use std::io::{self, BufRead, BufReader, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

use jdesk_core::chat::Clocks;
use jdesk_core::record::{Patch, Table};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::folders::create_private_folder;
use crate::{DataFolder, Database, StoreError, Written};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    ToAgent,
    FromAgent,
    /// The agent's error output.
    Stderr,
    /// An event of the helper's own that changed the chat, as JSON.
    Helper,
}

/// One line as it is stored.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredLine {
    /// The line's number in its segment. Row IDs are built from it.
    pub number: i64,
    /// The wall clock, in UTC milliseconds.
    pub at: i64,
    /// The steady clock, in milliseconds.
    pub since: i64,
    pub direction: Direction,
    /// The adapter and its version, such as `claude-agent-acp@0.120.1`.
    pub adapter: String,
    /// The line itself, without the line break at its end.
    pub line: String,
}

/// A line to add to a trace.
#[derive(Debug, Clone, Copy)]
pub struct TraceLine<'a> {
    pub at: Clocks,
    pub direction: Direction,
    pub text: &'a str,
}

/// Where one segment's trace is kept.
#[derive(Debug, Clone)]
pub struct TraceFiles {
    plain: PathBuf,
    compressed: PathBuf,
}

impl TraceFiles {
    pub fn new(folder: &DataFolder, chat_id: &str, segment_id: &str) -> TraceFiles {
        let chat = folder.traces().join(chat_id);
        TraceFiles {
            plain: chat.join(format!("{segment_id}.jsonl")),
            compressed: chat.join(format!("{segment_id}.jsonl.zst")),
        }
    }

    /// Reads every line in order. A last line that a crash cut off is left out.
    pub fn read(&self) -> Result<Vec<StoredLine>, StoreError> {
        let mut lines = Vec::new();
        if let Some(file) = open_if_there(&self.compressed)? {
            let decoder =
                zstd::Decoder::new(file).map_err(StoreError::io("read", &self.compressed))?;
            read_lines(&self.compressed, BufReader::new(decoder), &mut lines)?;
        }
        if let Some(file) = open_if_there(&self.plain)? {
            read_lines(&self.plain, BufReader::new(file), &mut lines)?;
        }
        Ok(lines)
    }

    /// Moves the lines of the plain file to the end of the compressed one. Does nothing when there is no plain file.
    /// Call it with no `Trace` open on these files.
    pub fn compress(&self) -> Result<(), StoreError> {
        let Some(mut plain) = open_if_there(&self.plain)? else {
            return Ok(());
        };
        let partial = self.compressed.with_extension("partial");
        let mut target = private_file(&partial, OpenOptions::new().create(true).truncate(true))?;
        if let Some(mut earlier) = open_if_there(&self.compressed)? {
            io::copy(&mut earlier, &mut target).map_err(StoreError::io("write", &partial))?;
        }
        // Zstandard reads frames that follow each other as one stream.
        zstd::stream::copy_encode(&mut plain, &mut target, zstd::DEFAULT_COMPRESSION_LEVEL)
            .and_then(|()| target.sync_all())
            .map_err(StoreError::io("write", &partial))?;

        // A crash between these two leaves the lines in both files. The reader takes each number once.
        fs::rename(&partial, &self.compressed).map_err(StoreError::io("rename", &partial))?;
        fs::remove_file(&self.plain).map_err(StoreError::io("delete", &self.plain))
    }
}

/// A segment's trace, open for new lines.
#[derive(Debug)]
pub struct Trace {
    file: File,
    path: PathBuf,
    /// The length of the file up to the end of its last whole line.
    bytes: u64,
    adapter: String,
    next_line: i64,
    is_whole: bool,
}

impl Trace {
    /// Opens the trace for new lines, creating it when it is missing.
    ///
    /// `next_line` is the number the segment's row says comes next. A trace that a crash left open may be further on.
    /// `line_after_rows` is one more than the highest number a row of the segment was made from. A power cut can take
    /// the last lines of the file and leave their rows, because only the database is saved to disk at each write.
    pub fn open(
        files: &TraceFiles,
        adapter: &str,
        next_line: i64,
        line_after_rows: i64,
    ) -> Result<Trace, StoreError> {
        if let Some(folder) = files.plain.parent() {
            create_private_folder(folder)?;
        }
        let mut earlier = Vec::new();
        let plain = open_if_there(&files.plain)?;
        let has_file = plain.is_some() || files.compressed.exists();
        let mut bytes = 0;
        if let Some(plain) = plain {
            bytes = read_lines(&files.plain, BufReader::new(plain), &mut earlier)?;
        }

        let file = private_file(&files.plain, OpenOptions::new().create(true).append(true))?;
        // What a crash left of a last line would run into the next one.
        file.set_len(bytes)
            .map_err(StoreError::io("shorten", &files.plain))?;
        let after_last = earlier.last().map_or(0, |line| line.number + 1);
        Ok(Trace {
            file,
            path: files.plain.clone(),
            bytes,
            adapter: adapter.to_string(),
            next_line: next_line.max(after_last).max(line_after_rows),
            is_whole: (has_file || next_line == 0) && line_after_rows <= next_line.max(after_last),
        })
    }

    /// The number the next line gets. The segment's row keeps it when the chat sleeps.
    pub fn next_line(&self) -> i64 {
        self.next_line
    }

    /// Names the adapter for the lines that follow. It tells its version only after the first lines.
    pub fn set_adapter(&mut self, adapter: String) {
        self.adapter = adapter;
    }

    /// False when lines are missing: the files of a segment that had some are gone, or a line could not be written.
    pub fn is_whole(&self) -> bool {
        self.is_whole
    }

    /// Adds a line and gives its number. A line that can't be written uses up its number too, because its row needs it.
    pub fn append(&mut self, line: TraceLine) -> (i64, Result<(), StoreError>) {
        let number = self.next_line;
        self.next_line += 1;
        let stored = StoredLine {
            number,
            at: line.at.wall.0,
            since: line.at.steady.0,
            direction: line.direction,
            adapter: self.adapter.clone(),
            line: line.text.to_string(),
        };
        let result = self.write(&stored);
        if result.is_err() {
            self.is_whole = false;
        }
        (number, result)
    }

    fn write(&mut self, stored: &StoredLine) -> Result<(), StoreError> {
        let mut text = serde_json::to_vec(stored).map_err(StoreError::BadRow)?;
        text.push(b'\n');
        if let Err(error) = self.file.write_all(&text) {
            // Part of the line may be there, as on a full disk.
            let _ = self.file.set_len(self.bytes);
            return Err(StoreError::io("write", &self.path)(error));
        }
        self.bytes += text.len() as u64;
        Ok(())
    }
}

/// Marks on the chat's row that lines of its trace are gone. The mark never goes back.
pub fn mark_trace_lost(database: &mut Database, chat_id: &str) -> Result<Written, StoreError> {
    database.write(&[Patch {
        table: Table::Chat,
        id: chat_id.to_string(),
        fields: Map::from_iter([("trace_whole".to_string(), Value::from(false))]),
    }])
}

/// Adds the lines of one file to `lines`, and gives the length of its whole lines in bytes.
/// Leaves out a last line with no line break, and a line whose number is already there.
fn read_lines(
    path: &Path,
    mut reader: impl BufRead,
    lines: &mut Vec<StoredLine>,
) -> Result<u64, StoreError> {
    let mut bytes = 0;
    let mut text = Vec::new();
    let mut place = 0;
    loop {
        text.clear();
        let count = reader
            .read_until(b'\n', &mut text)
            .map_err(StoreError::io("read", path))?;
        if text.last() != Some(&b'\n') {
            return Ok(bytes);
        }
        place += 1;
        bytes += count as u64;
        let line: StoredLine =
            serde_json::from_slice(&text).map_err(|source| StoreError::BadTrace {
                path: path.to_path_buf(),
                line: place,
                source,
            })?;
        if lines.last().is_none_or(|last| line.number > last.number) {
            lines.push(line);
        }
    }
}

fn open_if_there(path: &Path) -> Result<Option<File>, StoreError> {
    match File::open(path) {
        Ok(file) => Ok(Some(file)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(StoreError::io("open", path)(error)),
    }
}

/// Opens a file for writing. A new one can be read by its owner only.
fn private_file(path: &Path, options: &mut OpenOptions) -> Result<File, StoreError> {
    options
        .write(true)
        .mode(0o600)
        .open(path)
        .map_err(StoreError::io("open", path))
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    use jdesk_core::chat::{SteadyTime, WallTime};
    use jdesk_core::record::Row;

    use super::*;
    use crate::testing::{chat, folder};

    fn files(parent: &tempfile::TempDir) -> TraceFiles {
        TraceFiles::new(&folder(parent), "chat", "segment")
    }

    fn open(files: &TraceFiles, next_line: i64) -> Trace {
        Trace::open(files, "made-up-acp@1.0.0", next_line, 0).unwrap()
    }

    fn add(trace: &mut Trace, direction: Direction, text: &str) -> i64 {
        let at = Clocks {
            steady: SteadyTime(40),
            wall: WallTime(1_800_000_000_000),
        };
        let (number, result) = trace.append(TraceLine {
            at,
            direction,
            text,
        });
        result.unwrap();
        number
    }

    fn texts(files: &TraceFiles) -> Vec<(i64, String)> {
        let lines = files.read().unwrap();
        lines
            .into_iter()
            .map(|line| (line.number, line.line))
            .collect()
    }

    fn numbered(texts: &[&str]) -> Vec<(i64, String)> {
        (0..)
            .zip(texts.iter().map(|text| text.to_string()))
            .collect()
    }

    #[test]
    fn gives_back_each_line_as_it_was_written() {
        let parent = tempfile::tempdir().unwrap();
        let files = files(&parent);
        let mut trace = open(&files, 0);
        let raw = "{\"text\": \"a \\n break, a tab\\t and é\"}";
        add(&mut trace, Direction::ToAgent, raw);
        add(&mut trace, Direction::FromAgent, "not json\r");
        add(&mut trace, Direction::Stderr, "");
        add(&mut trace, Direction::Helper, "\"CancelAsked\"");

        let lines = files.read().unwrap();
        assert_eq!(
            lines[0],
            StoredLine {
                number: 0,
                at: 1_800_000_000_000,
                since: 40,
                direction: Direction::ToAgent,
                adapter: "made-up-acp@1.0.0".to_string(),
                line: raw.to_string(),
            }
        );
        let directions: Vec<Direction> = lines.iter().map(|line| line.direction).collect();
        assert_eq!(
            directions,
            [
                Direction::ToAgent,
                Direction::FromAgent,
                Direction::Stderr,
                Direction::Helper
            ]
        );
        assert_eq!(
            texts(&files),
            numbered(&[raw, "not json\r", "", "\"CancelAsked\""])
        );
        let mode = fs::metadata(&files.plain).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }

    #[test]
    fn a_torn_last_line_is_left_out_and_the_next_line_takes_its_place() {
        let parent = tempfile::tempdir().unwrap();
        let files = files(&parent);
        add(&mut open(&files, 0), Direction::FromAgent, "first");
        let mut file = OpenOptions::new().append(true).open(&files.plain).unwrap();
        file.write_all(b"{\"number\":1,\"at\":18").unwrap();
        assert_eq!(texts(&files), numbered(&["first"]));

        let mut trace = open(&files, 0);
        assert_eq!(add(&mut trace, Direction::FromAgent, "second"), 1);
        assert_eq!(texts(&files), numbered(&["first", "second"]));
    }

    #[test]
    fn a_compressed_trace_can_be_added_to_and_compressed_again() {
        let parent = tempfile::tempdir().unwrap();
        let files = files(&parent);
        add(&mut open(&files, 0), Direction::FromAgent, "one");
        files.compress().unwrap();
        assert!(!files.plain.exists());
        assert_eq!(texts(&files), numbered(&["one"]));

        add(&mut open(&files, 1), Direction::FromAgent, "two");
        assert_eq!(texts(&files), numbered(&["one", "two"]));
        files.compress().unwrap();
        files.compress().unwrap();
        add(&mut open(&files, 2), Direction::FromAgent, "three");
        assert_eq!(texts(&files), numbered(&["one", "two", "three"]));
        let mode = fs::metadata(&files.compressed)
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
    }

    #[test]
    fn lines_that_a_crash_left_in_both_files_are_read_once() {
        let parent = tempfile::tempdir().unwrap();
        let files = files(&parent);
        add(&mut open(&files, 0), Direction::FromAgent, "one");
        let plain = fs::read(&files.plain).unwrap();
        files.compress().unwrap();
        fs::write(&files.plain, plain).unwrap();

        add(&mut open(&files, 0), Direction::FromAgent, "two");
        assert_eq!(texts(&files), numbered(&["one", "two"]));
    }

    #[test]
    fn a_trace_with_lost_files_is_not_whole_and_repeats_no_number() {
        let parent = tempfile::tempdir().unwrap();
        let files = files(&parent);
        assert!(open(&files, 0).is_whole());
        add(&mut open(&files, 0), Direction::FromAgent, "one");
        assert!(open(&files, 1).is_whole());

        fs::remove_file(&files.plain).unwrap();
        let mut trace = open(&files, 1);
        assert!(!trace.is_whole());
        assert_eq!(add(&mut trace, Direction::FromAgent, "two"), 1);
    }

    #[test]
    fn a_trace_that_lost_its_last_lines_in_a_power_cut_repeats_no_number() {
        let parent = tempfile::tempdir().unwrap();
        let files = files(&parent);
        add(&mut open(&files, 0), Direction::FromAgent, "one");
        let with_rows_up_to = |line_after_rows: i64| {
            Trace::open(&files, "made-up-acp@1.0.0", 0, line_after_rows).unwrap()
        };
        assert!(with_rows_up_to(1).is_whole());
        let trace = with_rows_up_to(5);
        assert!(!trace.is_whole());
        assert_eq!(trace.next_line(), 5);
    }

    #[test]
    fn a_lost_trace_is_marked_on_its_chat() {
        let parent = tempfile::tempdir().unwrap();
        let mut database = Database::open(&folder(&parent)).unwrap();
        database.write(&[chat("one", 1)]).unwrap();
        let written = mark_trace_lost(&mut database, "one").unwrap();
        assert!(matches!(&written.rows[0], Row::Chat(chat) if !chat.trace_whole));
    }

    #[test]
    fn a_damaged_line_in_the_middle_is_an_error() {
        let parent = tempfile::tempdir().unwrap();
        let files = files(&parent);
        open(&files, 0);
        fs::write(&files.plain, "{\"number\":0\n{}\n").unwrap();
        assert!(matches!(
            files.read(),
            Err(StoreError::BadTrace { line: 1, .. })
        ));
    }
}
