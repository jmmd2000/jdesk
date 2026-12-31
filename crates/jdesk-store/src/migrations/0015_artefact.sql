CREATE TABLE artefact (
  id TEXT PRIMARY KEY,
  chat_id TEXT NOT NULL REFERENCES chat (id),
  path TEXT NOT NULL,
  kind TEXT NOT NULL,
  scripts_allowed INTEGER NOT NULL DEFAULT 0,
  created_at INTEGER NOT NULL,
  change INTEGER NOT NULL,
  extra TEXT NOT NULL DEFAULT '{}'
) STRICT;
CREATE INDEX artefact_by_change ON artefact (change);
CREATE UNIQUE INDEX artefact_by_path ON artefact (chat_id, path);
CREATE INDEX artefact_by_time ON artefact (created_at, id);

CREATE TABLE artefact_version (
  id TEXT PRIMARY KEY,
  artefact_id TEXT NOT NULL REFERENCES artefact (id),
  turn_id TEXT REFERENCES turn (id),
  position INTEGER NOT NULL,
  content_hash TEXT NOT NULL,
  size INTEGER NOT NULL,
  seen_at INTEGER NOT NULL,
  change INTEGER NOT NULL,
  extra TEXT NOT NULL DEFAULT '{}'
) STRICT;
CREATE INDEX artefact_version_by_change ON artefact_version (change);
CREATE UNIQUE INDEX artefact_version_by_position ON artefact_version (artefact_id, position);
