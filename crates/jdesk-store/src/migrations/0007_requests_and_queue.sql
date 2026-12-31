ALTER TABLE chat ADD COLUMN activity TEXT;

-- What an approval's card shows of its tool call, as it was when the agent asked.
ALTER TABLE approval ADD COLUMN kind TEXT NOT NULL DEFAULT 'other';
ALTER TABLE approval ADD COLUMN title TEXT NOT NULL DEFAULT 'Tool call';
ALTER TABLE approval ADD COLUMN command TEXT;
ALTER TABLE approval ADD COLUMN locations TEXT NOT NULL DEFAULT '[]';
ALTER TABLE question ADD COLUMN message TEXT NOT NULL DEFAULT '';

-- A client reads the queue in the chat's row, so a prompt taken out of it leaves nothing behind.
DELETE FROM queued_prompt WHERE removed_at IS NOT NULL;
ALTER TABLE queued_prompt DROP COLUMN removed_at;
DROP INDEX queued_prompt_by_change;
