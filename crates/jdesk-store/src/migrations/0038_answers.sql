-- What the user filled in on an HTML artefact, and what of it was last sent to the chat. Each is JSON, or null for nothing.
ALTER TABLE artefact ADD COLUMN answers TEXT;
ALTER TABLE artefact ADD COLUMN sent_answers TEXT;
