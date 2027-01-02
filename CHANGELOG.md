# Changelog

## [Unreleased]

### Added

- A subagent can start at a chosen reasoning level. Its level appears with its model.

- Open a step to read and copy its full command, input and output. Long commands show the latest output first.

- Status shows how often jdesk started each agent automatically in the last hour.

### Changed

- Artefacts open in the gallery with larger previews. Close returns to the tile, and the arrow keys move between files.

### Fixed

- Ctrl-clicking a jdesk link opens it in the app window.

- Every nearby web page gets its preview, in the app's theme.

- jdesk caps automatic starts at 20 per agent in any hour.

- A check of Codex's sign-in no longer starts the next one. Codex was started every 20 seconds.
- An open Usage panel asks each agent for its figures every 5 minutes.
- An install goes on when Windows gives no answer.
- Antigravity's limits stand under the models they are for, and its five-hour bars show how much of the time has passed.

## [0.2.1] - 2027-01-01

### Added

- Code blocks have syntax colours in replies, documents and Markdown artefacts.
- `/` opens the list of your own skills anywhere in a message.
- Settings can check an agent again after you have signed in.

### Changed

- Messages that go into a running turn stand under one heading.
- "Starting" shows only while an agent starts.

### Fixed

- A message in a very long Claude chat reaches the agent at once, when nothing else has written to that chat.
- A message shows as soon as you send it. When it can't be sent, it goes back into the message box.
- A chat stays in place while an agent works.
- A new sign-in is noticed within a minute, with the models and the plan that come with it.
- An agent can start a subagent with any model that the other agent offers now.

## [0.2.0] - 2027-01-01

### Added

- A report has the versions, the settings and the logs for someone who looks into a problem. It names no chat and no folder of yours. The Settings page shows it and saves it, and `jdesk report` prints it.
- The window writes a log, `window.log`.
- What goes wrong in a page and what is slow is in the helper's log, also when a page could not start.
- One installer for both sides. The window puts the helper in WSL by itself and shows each step. A newer installer updates both.
- When something stops the setup, such as a missing Node, the page says what to do and tries again.
- Uninstalling jdesk in Windows can remove it from WSL too. The chats and the backups stay.
- A message that you send while an agent works goes into its turn. It can wait for the turn to end instead.
- An MCP server that you have in one agent can be used in every agent, with one switch.
- "Use it here" closes an idle Claude that still has a chat from outside open, so that the chat can go on in jdesk.
- An artefact opens beside the chat at full height, from its card.
- What you fill in on a web page artefact can go to the chat that made it. You see the exact message and send it yourself.
- Settings for the text size, the density, motion, the clouds, long lines of code, thoughts, and the key that sends a message.
- The chat list can be one list by last activity, with no groups.

### Changed

- The logs name no folder and no file of yours, and leave out the words of an agent.
- An agent starts while you type, so its first answer comes sooner. A chat with Codex also skips a wait of two seconds.
- A long reply takes half the work to draw as it arrives, and a chat that loads within 0.4 seconds shows with no effect before it.
- On a new install the models of each agent show as soon as that agent has answered.
- A Windows alert comes within a second. Only the news of the 3 seconds after it is put together.
- The scripts of an HTML artefact run unless you turn them off. It still has no network.
- The set-up check is on the Settings page, and no longer looks for a push guard.
- jdesk's MCP servers and those of the agents are in one list.
- A chat waits for its subagents without asking you first.
- An artefact has a colour and words of its own in the work strip.

### Fixed

- A chat from outside shows its messages at once when it is first opened. They stayed hidden for up to 4 seconds while its tool calls were read.
- `jdesk status` shows the free space of the Windows drive under WSL's disk, and warns when it is under 20 GB. WSL itself doesn't know that space.
- A message that is added to an Antigravity chat outside jdesk, in the moment in which jdesk reads that chat, is brought in too.
- Messages that wait say why also when the PC's clock was put back a moment before.
- A turn is no longer cut short when the disk is so slow that a backup holds its write up for more than 5 seconds.
- A page no longer opens without its styles, and an open page takes up a new version of jdesk with the next click.
- A chat from outside goes on with the model that it last had in Claude or Codex.
- The pickers of the message box no longer overlap in a narrow chat.
- The kinds, the filters and the results of a search line up with the search field.
- Alerts carry the name and the icon of jdesk again after an uninstall and a new install with the chats kept.

## [0.1.0] - 2026-12-31

The first release.

### Added

- Chats with Claude Code, Codex and Antigravity in one window. Each agent uses the sign-in and the plan you already have.
- Approvals, questions, a queue for the next prompts, and a way to stop a turn.
- The Desk: every chat in one table, with the ones that wait for an answer first.
- A handover, which goes on with a chat in another agent. You see the exact text before it goes out, with secrets hidden.
- Subagents: a map of who started whom. A chat can also have another of the agents do a part of its work.
- Summaries of a chat and of a whole project, written by a small model.
- Search in the titles, the messages and the artefacts. An archive for chats that are done.
- Chats that were started in a terminal are in the list, can be read as they grow, and can go on in jdesk.
- Artefacts: each version of a file that an agent makes to be looked at is kept. An HTML one is shown with no network.
- One list of MCP servers for every agent, and a panel with the tools that a chat has called.
- A check of the instructions, skills and MCP servers that each agent has.
- How much of each plan's limits is gone, and when they reset.
- Windows alerts when a chat needs an answer, finishes, fails or stalls. They are off until you turn them on. The PC stays awake while a chat works.
- A window for Windows, with the number of chats that wait on its taskbar icon.
- A backup once a day to a folder you choose, and a copy of the database before each update.
- An installer for WSL that changes nothing in Windows but the backup folder, and an uninstaller that reverses what it changed and keeps the chats.
- A switch that keeps jdesk running with no window open, from the Windows sign-in on. It is off until you turn it on.
