-- What an agent offered in a session with no chat. It stands in until the agent has had a chat.
CREATE TABLE offer (
  agent TEXT PRIMARY KEY,
  options TEXT NOT NULL,
  commands TEXT NOT NULL,
  model TEXT,
  effort TEXT,
  seen_at INTEGER NOT NULL
) STRICT, WITHOUT ROWID;
