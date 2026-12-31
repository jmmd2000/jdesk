-- What the user has chosen, as JSON. There is one row, with the ID 1.
CREATE TABLE settings (
  id INTEGER PRIMARY KEY CHECK (id = 1),
  settings TEXT NOT NULL
) STRICT;

-- Whether the agent's stored sign-in worked when it was last used. Null until it has been used.
ALTER TABLE account ADD COLUMN is_signed_in INTEGER CHECK (is_signed_in IN (0, 1));
