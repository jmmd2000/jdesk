-- One row for each content file in a backup folder, so that a backup never has to list the folder.
-- `last_named_on` is the date of the newest daily copy whose rows name the file.
CREATE TABLE backup_file (
  folder TEXT NOT NULL,
  hash TEXT NOT NULL,
  last_named_on TEXT NOT NULL,
  PRIMARY KEY (folder, hash)
) STRICT, WITHOUT ROWID;
