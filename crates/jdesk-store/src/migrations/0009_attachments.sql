-- When a client last uploaded the file, in UTC milliseconds. The sweep leaves a new upload alone for a day.
ALTER TABLE content ADD COLUMN uploaded_at INTEGER;

-- An attachment was a hash alone. Every one so far is an image from an agent.
UPDATE message SET attachments = (
  SELECT json_group_array(json_object(
    'hash', value, 'name', 'image', 'mime_type', 'image/png',
    'size', COALESCE((SELECT size FROM content WHERE hash = value), 0)
  )) FROM json_each(message.attachments)
) WHERE attachments != '[]';
