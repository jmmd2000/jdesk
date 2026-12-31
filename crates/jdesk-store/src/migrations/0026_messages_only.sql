-- The segment has only what the user and the agent said in a session from outside. The rest comes when the chat is opened.
ALTER TABLE segment ADD COLUMN messages_only INTEGER NOT NULL DEFAULT 0;

-- What `updated_at` was when the session could not be read in the background.
ALTER TABLE outside_session ADD COLUMN updated_when_failed INTEGER;
