-- The folder that the user chose for the daily backup. It has no row for the one inside the data folder.
CREATE TABLE backup_folder (
  id INTEGER PRIMARY KEY CHECK (id = 1),
  path TEXT NOT NULL
) STRICT;
-- The size of each copied file, so that nothing has to list the folder. A file from before that is no longer in the data
-- folder counts as empty.
ALTER TABLE backup_file ADD COLUMN bytes INTEGER NOT NULL DEFAULT 0;
UPDATE backup_file SET bytes = coalesce((SELECT size FROM content WHERE content.hash = backup_file.hash), 0);
