-- Set while the agent has the prompt for the turn that runs and has not taken it yet.
ALTER TABLE queued_prompt ADD COLUMN goes_in INTEGER NOT NULL DEFAULT 0;
