-- A note is called a summary from now on. The rows and the turns that wrote them stay.
ALTER TABLE note RENAME TO summary;
DROP INDEX note_by_change;
DROP INDEX note_by_chat;
CREATE INDEX summary_by_change ON summary (change);
CREATE INDEX summary_by_chat ON summary (chat_id, change);
UPDATE turn SET kind = 'summary' WHERE kind = 'note';
UPDATE layout SET layout = replace(layout, '"note"', '"summary"');
