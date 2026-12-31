-- What the user has allowed a folder to make an agent run. `listed` is a hash of the list that was shown.
CREATE TABLE folder_trust (
  folder TEXT NOT NULL,
  agent TEXT NOT NULL,
  listed TEXT NOT NULL,
  trusted_at INTEGER NOT NULL,
  PRIMARY KEY (folder, agent)
) STRICT, WITHOUT ROWID;
