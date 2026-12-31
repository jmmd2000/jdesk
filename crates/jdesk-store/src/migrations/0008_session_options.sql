-- These held an agent's own JSON. The next session that opens fills them again, in one shape for every agent.
UPDATE segment SET options = NULL, commands = NULL;
