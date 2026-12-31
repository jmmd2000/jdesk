-- The model that wrote the summary. Null for one that the chat's own agent wrote in a turn.
ALTER TABLE summary ADD COLUMN model TEXT;
-- In how many parts the chat was read.
ALTER TABLE summary ADD COLUMN parts INTEGER NOT NULL DEFAULT 1;
-- The newest turn that had ended when the chat was read.
ALTER TABLE summary ADD COLUMN last_turn_id TEXT;
UPDATE summary SET last_turn_id = (
  SELECT turn.id FROM turn JOIN segment ON segment.id = turn.segment_id
  WHERE segment.chat_id = summary.chat_id AND turn.kind != 'summary' AND turn.ended_at IS NOT NULL
    AND turn.started_at <= summary.written_at AND NOT segment.hidden
  ORDER BY segment.position DESC, turn.position DESC LIMIT 1
);
-- The newest turn when jdesk last had the chat summed up by itself, whatever came of it.
ALTER TABLE chat ADD COLUMN auto_summary_turn_id TEXT;
