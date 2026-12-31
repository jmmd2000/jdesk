-- A diff was two whole texts. It is now a unified diff with its line counts, which SQL can't make. The texts are in
-- the chat's trace.
UPDATE tool_call SET diffs = '[]' WHERE diffs != '[]';
