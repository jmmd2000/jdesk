-- One summary for each project, made from the newest summary of each of its chats. A new one replaces the old one.
CREATE TABLE project_summary (
  id TEXT PRIMARY KEY,
  project_id TEXT NOT NULL UNIQUE REFERENCES project (id),
  done TEXT NOT NULL,
  -- What each chat's summary says under Decided and Left, as a JSON list.
  chats TEXT NOT NULL,
  agent TEXT NOT NULL,
  model TEXT,
  written_at INTEGER NOT NULL
) STRICT;
