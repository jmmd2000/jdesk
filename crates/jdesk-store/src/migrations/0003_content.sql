-- One row for each content file. `first_seen` is a time in UTC milliseconds.
CREATE TABLE content (
  hash TEXT PRIMARY KEY,
  size INTEGER NOT NULL,
  first_seen INTEGER NOT NULL
) STRICT, WITHOUT ROWID;

CREATE TABLE queued_prompt (
  id TEXT PRIMARY KEY,
  chat_id TEXT NOT NULL REFERENCES chat (id),
  position INTEGER NOT NULL,
  text TEXT NOT NULL,
  attachments TEXT NOT NULL DEFAULT '[]',
  created_at INTEGER NOT NULL,
  change INTEGER NOT NULL,
  extra TEXT NOT NULL DEFAULT '{}'
) STRICT;
CREATE INDEX queued_prompt_by_change ON queued_prompt (change);
CREATE INDEX queued_prompt_by_position ON queued_prompt (chat_id, position);

ALTER TABLE message ADD COLUMN text_bytes INTEGER;
ALTER TABLE tool_call ADD COLUMN attachments TEXT NOT NULL DEFAULT '[]';

-- The rows still running, which are few. They are looked for when a chat's agent stops.
CREATE INDEX turn_running ON turn (segment_id) WHERE status = 'running';
CREATE INDEX message_open ON message (chat_id) WHERE final = 0;
CREATE INDEX tool_call_running ON tool_call (chat_id) WHERE ended_at IS NULL;
CREATE INDEX subagent_running ON subagent (chat_id) WHERE ended_at IS NULL;
