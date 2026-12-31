-- A session that an agent lists and that jdesk did not start.
CREATE TABLE outside_session (
  id TEXT PRIMARY KEY,
  agent TEXT NOT NULL,
  session_id TEXT NOT NULL,
  project_id TEXT,
  folder TEXT NOT NULL,
  title TEXT,
  updated_at INTEGER NOT NULL,
  updated_after_load INTEGER,
  -- What `updated_at` was when the session was last read.
  updated_when_read INTEGER,
  chat_id TEXT REFERENCES chat (id),
  hidden INTEGER NOT NULL DEFAULT 0,
  change INTEGER NOT NULL
) STRICT;
CREATE UNIQUE INDEX outside_session_by_session ON outside_session (agent, session_id);
CREATE INDEX outside_session_by_change ON outside_session (change);
CREATE INDEX outside_session_by_chat ON outside_session (chat_id);

-- The session that the segment's own starts as a copy of.
ALTER TABLE segment ADD COLUMN fork_of TEXT;

-- The chats from outside that come after the same chat share its number, and their time puts them in order.
DROP INDEX chat_by_activity;
CREATE INDEX chat_by_activity ON chat (activity_change, last_activity_at, id);
