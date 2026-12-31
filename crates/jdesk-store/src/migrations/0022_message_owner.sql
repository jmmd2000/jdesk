-- The messages and calls of one turn and of one subagent.
CREATE INDEX message_by_turn ON message (turn_id, position);
CREATE INDEX message_by_subagent ON message (subagent_id, position) WHERE subagent_id IS NOT NULL;
CREATE INDEX tool_call_by_turn ON tool_call (turn_id, position);
CREATE INDEX tool_call_by_subagent ON tool_call (subagent_id, position) WHERE subagent_id IS NOT NULL;

CREATE INDEX subagent_by_chat ON subagent (chat_id);
-- The chats that a chat started.
CREATE INDEX chat_by_parent ON chat (parent_chat_id) WHERE parent_chat_id IS NOT NULL;
