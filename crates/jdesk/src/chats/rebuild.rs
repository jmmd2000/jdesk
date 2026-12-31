//! Makes a chat's rows again from its trace, for when a line was once read wrong.

use std::sync::Arc;

use jdesk_core::chat::{Clocks, SteadyTime, WallTime};
use jdesk_core::record::Segment;
use jdesk_core::replay::{Recorded, Replay, TracedLine};
use jdesk_store::{
    ContentStore, DataFolder, Database, Direction, Reader, RebuildSource, RebuiltChat, StopSign,
    StoreError, StoredLine, TraceFiles,
};

use super::agents;
use super::error::ChatError;
use crate::error::HelperError;

/// Reads the trace, makes the new rows and copies the database. The chat itself is as it was.
/// It is slow, so call it on a blocking thread. The chat must be asleep.
pub fn prepare(
    folder: &DataFolder,
    contents: &Arc<ContentStore>,
    chat_id: &str,
) -> Result<RebuiltChat, ChatError> {
    let source = Reader::open(folder)
        .and_then(|mut reader| reader.rebuild_source(chat_id))
        .map_err(HelperError::Store)?
        .ok_or(ChatError::UnknownChat)?;
    let rebuilt = replay(folder, &source)
        .and_then(|recorded| source.build(folder, contents, recorded))
        .map_err(HelperError::Store)?;
    Database::open_for_upkeep(folder, &StopSign::default())
        .and_then(|database| database.copy_before_rebuild(folder))
        .map_err(HelperError::Store)?;
    Ok(rebuilt)
}

fn replay(folder: &DataFolder, source: &RebuildSource) -> Result<Vec<Recorded>, StoreError> {
    let mut replay = Replay::new(source.chat.id.clone(), Box::new(agents::reader));
    for segment in &source.segments {
        let lines = TraceFiles::new(folder, &source.chat.id, &segment.id).read()?;
        if !is_whole(segment, &lines) {
            return Err(StoreError::TraceNotWhole(source.chat.id.clone()));
        }
        replay.start_segment(&segment.id, segment.agent);
        for stored in &lines {
            let line = match stored.direction {
                Direction::FromAgent => TracedLine::FromAgent(&stored.line),
                Direction::ToAgent => TracedLine::ToAgent(&stored.line),
                Direction::Helper => TracedLine::Own(&stored.line),
                Direction::Stderr => continue,
            };
            let at = Clocks {
                steady: SteadyTime(stored.since),
                wall: WallTime(stored.at),
            };
            replay
                .take(stored.number, at, line)
                .map_err(StoreError::BadRow)?;
        }
    }
    Ok(replay.finish())
}

/// Whether every line up to the segment's next one is there.
fn is_whole(segment: &Segment, lines: &[StoredLine]) -> bool {
    let has_no_gap = (0..).zip(lines).all(|(number, line)| line.number == number);
    has_no_gap && i64::try_from(lines.len()).is_ok_and(|count| count >= segment.next_line)
}
