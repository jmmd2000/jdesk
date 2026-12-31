-- Alerts are off until the user turns them on. They were on before, so a database that has been used keeps them on.
-- Its upkeep writes to `meta` within its first run.
INSERT INTO settings (id, settings)
SELECT 1, '{}' WHERE (EXISTS (SELECT 1 FROM meta) OR EXISTS (SELECT 1 FROM chat)) AND NOT EXISTS (SELECT 1 FROM settings);

UPDATE settings
SET settings = json_set(settings, '$.alerts', json('{"needs_answer":true,"finished":true,"failed":true}'))
WHERE json_extract(settings, '$.alerts') IS NULL;
