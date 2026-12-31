-- What the last reply of a session from outside ran on, as the agent last told it. A chat whose own choice is another one keeps
-- its own.
ALTER TABLE outside_session ADD COLUMN model TEXT;
ALTER TABLE outside_session ADD COLUMN effort TEXT;
