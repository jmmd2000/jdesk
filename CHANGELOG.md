# Changelog

## [0.1.0] - 2026-12-31

The first release.

### Added

- Chats with Claude Code, Codex and Antigravity in one window. Each agent uses the sign-in and the plan you already have.
- Approvals, questions and a way to stop a turn. A message that you send while an agent works goes into its turn, or waits for the turn to end.
- A chat list by project, agent, state or last activity.
- The Desk: every chat in one table, with the ones that wait for an answer first.
- A handover, which goes on with a chat in another agent. You see the exact text before it goes out, with secrets hidden.
- Subagents: a map of who started whom. A chat can also have another of the agents do a part of its work.
- Summaries of a chat and of a whole project, written by a small model.
- Search in the titles, the messages and the artefacts. An archive for chats that are done.
- Chats that were started in a terminal are in the list, can be read as they grow, and can go on in jdesk. Claude and Codex keep the model that the chat had. When an idle Claude still has such a chat open, one press closes it.
- Artefacts: each version of a file that an agent makes to be looked at is kept. One opens beside the chat at full height. An HTML one runs its scripts, with no network, and you can turn them off.
- One list of MCP servers with those of every agent. A switch lets every agent use a server that only one of them has. A panel shows the tools that a chat has called.
- Settings for the theme, the text size, the density, motion, long lines of code and the key that sends a message.
- A check of the instructions, skills and MCP servers that each agent has.
- How much of each plan's limits is gone, and when they reset.
- Windows alerts when a chat needs an answer, finishes, fails or stalls. They are off until you turn them on. The PC stays awake while a chat works.
- A window for Windows, with the number of chats that wait on its taskbar icon.
- A backup once a day to a folder you choose, and a copy of the database before each update.
- An installer for WSL that changes nothing in Windows but the backup folder, and an uninstaller that reverses what it changed and keeps the chats.
- A switch that keeps jdesk running with no window open, from the Windows sign-in on. It is off until you turn it on.
