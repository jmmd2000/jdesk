-- The scripts of an HTML artefact run unless the user turned them off.
ALTER TABLE artefact ADD COLUMN scripts_on INTEGER NOT NULL DEFAULT 1;
-- A 0 from before stands for "off" and for "never set". A row that changed after its newest version was set by hand, because
-- a new version is the only other thing that changes it.
UPDATE artefact SET scripts_on = 0
WHERE scripts_allowed = 0
  AND change > (SELECT MAX(version.change) FROM artefact_version AS version WHERE version.artefact_id = artefact.id);
ALTER TABLE artefact DROP COLUMN scripts_allowed;
ALTER TABLE artefact RENAME COLUMN scripts_on TO scripts_allowed;
