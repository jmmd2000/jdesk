-- The MCP servers that are switched on for every agent, each with the agent whose config it is read from.
CREATE TABLE shared_server (
  server TEXT COLLATE NOCASE PRIMARY KEY,
  agent TEXT NOT NULL
) STRICT, WITHOUT ROWID;
