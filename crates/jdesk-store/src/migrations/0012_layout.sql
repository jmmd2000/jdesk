-- Where the interface's panels are. There is one row, with the ID `layout`.
CREATE TABLE layout (
  id TEXT PRIMARY KEY,
  layout TEXT NOT NULL,
  change INTEGER NOT NULL
) STRICT;
