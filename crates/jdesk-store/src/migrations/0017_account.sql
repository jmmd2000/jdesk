-- The account that each agent uses, as the agent last told of it.
CREATE TABLE account (
  agent TEXT PRIMARY KEY,
  plan TEXT,
  seen_at INTEGER NOT NULL
) STRICT, WITHOUT ROWID;
