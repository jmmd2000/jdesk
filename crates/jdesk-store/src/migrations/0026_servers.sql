-- The MCP servers that the agent started with, by name. Null for a segment from before this, or from outside jdesk.
ALTER TABLE segment ADD COLUMN servers TEXT;
