-- `change` is the number of the write that last touched the row.
-- `extra` holds JSON fields that have no column of their own.
-- `position` places a row in its chat's thread. In `segment` and `turn` it counts within the parent.

CREATE TABLE chat (
  id TEXT PRIMARY KEY,
  project_id TEXT,
  folder TEXT NOT NULL,
  title TEXT,
  title_by_user TEXT,
  origin TEXT NOT NULL,
  parent_chat_id TEXT REFERENCES chat (id),
  parent_turn_id TEXT REFERENCES turn (id),
  trace_whole INTEGER NOT NULL DEFAULT 1,
  mode TEXT,
  model TEXT,
  effort TEXT,
  archived_at INTEGER,
  seen_change INTEGER NOT NULL DEFAULT 0,
  last_error TEXT,
  generation INTEGER NOT NULL DEFAULT 0,
  created_at INTEGER NOT NULL,
  last_activity_at INTEGER NOT NULL,
  change INTEGER NOT NULL,
  extra TEXT NOT NULL DEFAULT '{}'
) STRICT;
CREATE INDEX chat_by_change ON chat (change);
CREATE INDEX chat_by_activity ON chat (last_activity_at, id) WHERE archived_at IS NULL;

CREATE TABLE segment (
  id TEXT PRIMARY KEY,
  chat_id TEXT NOT NULL REFERENCES chat (id),
  position INTEGER NOT NULL,
  agent TEXT NOT NULL,
  session_id TEXT,
  adapter_version TEXT,
  engine_version TEXT,
  options TEXT,
  commands TEXT,
  next_line INTEGER NOT NULL DEFAULT 0,
  handover_pending INTEGER NOT NULL DEFAULT 0,
  source TEXT NOT NULL,
  read_cursor TEXT,
  read_short INTEGER NOT NULL DEFAULT 0,
  hidden INTEGER NOT NULL DEFAULT 0,
  started_at INTEGER NOT NULL,
  ended_at INTEGER,
  change INTEGER NOT NULL,
  extra TEXT NOT NULL DEFAULT '{}'
) STRICT;
CREATE INDEX segment_by_change ON segment (change);
CREATE INDEX segment_by_chat ON segment (chat_id, position);

CREATE TABLE turn (
  id TEXT PRIMARY KEY,
  segment_id TEXT NOT NULL REFERENCES segment (id),
  position INTEGER NOT NULL,
  kind TEXT NOT NULL,
  status TEXT NOT NULL,
  stalled INTEGER NOT NULL DEFAULT 0,
  slept INTEGER NOT NULL DEFAULT 0,
  stop_reason TEXT,
  error TEXT,
  cancel_step TEXT,
  plan TEXT,
  started_at INTEGER NOT NULL,
  ended_at INTEGER,
  change INTEGER NOT NULL,
  extra TEXT NOT NULL DEFAULT '{}'
) STRICT;
CREATE INDEX turn_by_change ON turn (change);
CREATE INDEX turn_by_segment ON turn (segment_id, position);

CREATE TABLE subagent (
  id TEXT PRIMARY KEY,
  chat_id TEXT NOT NULL REFERENCES chat (id),
  turn_id TEXT NOT NULL REFERENCES turn (id),
  agent_session_id TEXT,
  agent_tool_id TEXT,
  title TEXT,
  kind TEXT,
  state TEXT NOT NULL,
  stop_reason TEXT,
  started_at INTEGER NOT NULL,
  ended_at INTEGER,
  change INTEGER NOT NULL,
  extra TEXT NOT NULL DEFAULT '{}'
) STRICT;
CREATE INDEX subagent_by_change ON subagent (change);
CREATE INDEX subagent_by_turn ON subagent (turn_id);

CREATE TABLE message (
  id TEXT PRIMARY KEY,
  turn_id TEXT NOT NULL REFERENCES turn (id),
  chat_id TEXT NOT NULL REFERENCES chat (id),
  position INTEGER NOT NULL,
  role TEXT NOT NULL,
  subagent_id TEXT REFERENCES subagent (id),
  agent_message_id TEXT,
  text TEXT NOT NULL DEFAULT '',
  content_hash TEXT,
  attachments TEXT NOT NULL DEFAULT '[]',
  final INTEGER NOT NULL DEFAULT 0,
  change INTEGER NOT NULL,
  extra TEXT NOT NULL DEFAULT '{}'
) STRICT;
CREATE INDEX message_by_change ON message (change);
CREATE INDEX message_by_position ON message (chat_id, position);

CREATE TABLE tool_call (
  id TEXT PRIMARY KEY,
  turn_id TEXT NOT NULL REFERENCES turn (id),
  chat_id TEXT NOT NULL REFERENCES chat (id),
  position INTEGER NOT NULL,
  agent_tool_id TEXT NOT NULL,
  subagent_id TEXT REFERENCES subagent (id),
  -- The defaults are the ones ACP gives a call that names no kind or status.
  kind TEXT NOT NULL DEFAULT 'other',
  title TEXT NOT NULL,
  status TEXT NOT NULL DEFAULT 'pending',
  locations TEXT NOT NULL DEFAULT '[]',
  input_preview TEXT,
  input_hash TEXT,
  output_preview TEXT,
  output_hash TEXT,
  diffs TEXT NOT NULL DEFAULT '[]',
  long_running INTEGER NOT NULL DEFAULT 0,
  started_at INTEGER NOT NULL,
  ended_at INTEGER,
  change INTEGER NOT NULL,
  extra TEXT NOT NULL DEFAULT '{}'
) STRICT;
CREATE INDEX tool_call_by_change ON tool_call (change);
CREATE INDEX tool_call_by_position ON tool_call (chat_id, position);

CREATE TABLE approval (
  id TEXT PRIMARY KEY,
  turn_id TEXT NOT NULL REFERENCES turn (id),
  chat_id TEXT NOT NULL REFERENCES chat (id),
  position INTEGER NOT NULL,
  tool_call_id TEXT REFERENCES tool_call (id),
  request_id TEXT NOT NULL,
  subagent_id TEXT REFERENCES subagent (id),
  options TEXT NOT NULL,
  asked_at INTEGER NOT NULL,
  answered_at INTEGER,
  answer TEXT,
  change INTEGER NOT NULL,
  extra TEXT NOT NULL DEFAULT '{}'
) STRICT;
CREATE INDEX approval_by_change ON approval (change);
CREATE INDEX approval_by_position ON approval (chat_id, position);
CREATE INDEX approval_open ON approval (chat_id, position) WHERE answered_at IS NULL;

CREATE TABLE question (
  id TEXT PRIMARY KEY,
  turn_id TEXT NOT NULL REFERENCES turn (id),
  chat_id TEXT NOT NULL REFERENCES chat (id),
  position INTEGER NOT NULL,
  tool_call_id TEXT REFERENCES tool_call (id),
  request_id TEXT NOT NULL,
  subagent_id TEXT REFERENCES subagent (id),
  options TEXT NOT NULL,
  asked_at INTEGER NOT NULL,
  answered_at INTEGER,
  answer TEXT,
  change INTEGER NOT NULL,
  extra TEXT NOT NULL DEFAULT '{}'
) STRICT;
CREATE INDEX question_by_change ON question (change);
CREATE INDEX question_by_position ON question (chat_id, position);
CREATE INDEX question_open ON question (chat_id, position) WHERE answered_at IS NULL;

CREATE TABLE usage (
  id TEXT PRIMARY KEY,
  turn_id TEXT NOT NULL REFERENCES turn (id),
  subagent_id TEXT REFERENCES subagent (id),
  context_used INTEGER,
  context_size INTEGER,
  tokens TEXT,
  cost REAL,
  change INTEGER NOT NULL,
  extra TEXT NOT NULL DEFAULT '{}'
) STRICT;
CREATE INDEX usage_by_change ON usage (change);
CREATE INDEX usage_by_turn ON usage (turn_id);
