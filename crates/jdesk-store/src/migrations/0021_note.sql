CREATE TABLE note (
  id TEXT PRIMARY KEY,
  chat_id TEXT NOT NULL REFERENCES chat (id),
  project_id TEXT,
  agent TEXT NOT NULL,
  raw TEXT NOT NULL,
  written_at INTEGER NOT NULL,
  change INTEGER NOT NULL
) STRICT;
CREATE INDEX note_by_change ON note (change);
CREATE INDEX note_by_chat ON note (chat_id, change);

-- What goes to a new session before its first prompt, when the user has seen it. It goes once the text has gone out.
ALTER TABLE segment ADD COLUMN handover_text TEXT;
