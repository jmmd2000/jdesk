-- A question may have no request to reply to. Its answer then goes to the agent as a prompt.
CREATE TABLE question_new (
  id TEXT PRIMARY KEY,
  turn_id TEXT NOT NULL REFERENCES turn (id),
  chat_id TEXT NOT NULL REFERENCES chat (id),
  position INTEGER NOT NULL,
  tool_call_id TEXT REFERENCES tool_call (id),
  request_id TEXT,
  subagent_id TEXT REFERENCES subagent (id),
  message TEXT NOT NULL DEFAULT '',
  options TEXT NOT NULL,
  asked_at INTEGER NOT NULL,
  answered_at INTEGER,
  answer TEXT,
  change INTEGER NOT NULL,
  extra TEXT NOT NULL DEFAULT '{}'
) STRICT;
INSERT INTO question_new
  (id, turn_id, chat_id, position, tool_call_id, request_id, subagent_id, message, options, asked_at, answered_at, answer, change, extra)
  SELECT id, turn_id, chat_id, position, tool_call_id, request_id, subagent_id, message, options, asked_at, answered_at, answer, change, extra
  FROM question;
DROP TABLE question;
ALTER TABLE question_new RENAME TO question;
CREATE INDEX question_by_change ON question (change);
CREATE INDEX question_by_position ON question (chat_id, position);
CREATE INDEX question_open ON question (chat_id, position) WHERE answered_at IS NULL;
