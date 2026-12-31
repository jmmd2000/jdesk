-- The newest figure of each meter of each agent's plan.
CREATE TABLE quota (
  agent TEXT NOT NULL,
  pool TEXT NOT NULL,
  meter TEXT NOT NULL,
  label TEXT NOT NULL,
  window TEXT,
  used_percent REAL,
  resets_at INTEGER,
  state TEXT,
  seen_at INTEGER NOT NULL,
  PRIMARY KEY (agent, pool, meter)
) STRICT, WITHOUT ROWID;
