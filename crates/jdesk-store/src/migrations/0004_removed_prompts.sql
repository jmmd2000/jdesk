-- When the user took the prompt out of the queue, in UTC milliseconds. The row stays, with no text,
-- so that a client that was away learns of it from the row's change number.
ALTER TABLE queued_prompt ADD COLUMN removed_at INTEGER;
