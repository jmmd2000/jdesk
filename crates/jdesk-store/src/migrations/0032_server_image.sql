-- The image that the user gave to the MCP servers of a name. It stays when no server has the name any more.
CREATE TABLE server_image (
  server TEXT PRIMARY KEY,
  content_hash TEXT NOT NULL
) STRICT, WITHOUT ROWID;
