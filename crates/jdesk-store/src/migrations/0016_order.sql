-- The number of the write that last set `last_activity_at`. The chat list is in this order, because the clock can jump
-- back. The chats that are there get numbers from before the first write.
ALTER TABLE chat ADD COLUMN activity_change INTEGER NOT NULL DEFAULT 0;
UPDATE chat SET activity_change = 1 - newer.place FROM (
  SELECT id, ROW_NUMBER() OVER (ORDER BY last_activity_at DESC, id DESC) AS place FROM chat
) AS newer WHERE newer.id = chat.id;
DROP INDEX chat_by_activity;
CREATE INDEX chat_by_activity ON chat (activity_change, id) WHERE archived_at IS NULL;

-- The list of artefacts is in the order of their first versions, which `artefact_version_by_change` serves.
DROP INDEX artefact_by_time;
