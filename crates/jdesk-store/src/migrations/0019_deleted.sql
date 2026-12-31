-- Archived chats are in the chat list too.
DROP INDEX chat_by_activity;
CREATE INDEX chat_by_activity ON chat (activity_change, id);

-- A chat that was deleted, so that a client that was away learns of it.
CREATE TABLE deleted_chat (
  id TEXT PRIMARY KEY,
  generation INTEGER NOT NULL,
  change INTEGER NOT NULL
) STRICT, WITHOUT ROWID;
CREATE INDEX deleted_chat_by_change ON deleted_chat (change);

-- A session of a deleted chat. The agent still has it and goes on listing it.
CREATE TABLE deleted_session (
  agent TEXT NOT NULL,
  session_id TEXT NOT NULL,
  PRIMARY KEY (agent, session_id)
) STRICT, WITHOUT ROWID;
