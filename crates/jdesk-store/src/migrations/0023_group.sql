-- The chats that were started together with one prompt have the same one.
ALTER TABLE chat ADD COLUMN group_id TEXT;
CREATE INDEX chat_by_group ON chat (group_id) WHERE group_id IS NOT NULL;
