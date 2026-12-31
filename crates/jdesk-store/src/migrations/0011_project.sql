-- A project is a git repo. `remote` is its address in the form that is the same for SSH and HTTPS.
CREATE TABLE project (
  id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  remote TEXT,
  path TEXT,
  change INTEGER NOT NULL,
  extra TEXT NOT NULL DEFAULT '{}'
) STRICT;
CREATE INDEX project_by_change ON project (change);
CREATE UNIQUE INDEX project_by_remote ON project (remote) WHERE remote IS NOT NULL;
CREATE UNIQUE INDEX project_by_path ON project (path) WHERE remote IS NULL;
