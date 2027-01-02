---
title: Interface
tags: [ai_made, jdesk, docs]
---

# Interface

The interface is a single-page app in `ui/`. It is built to static files, talks to the helper over one WebSocket, with a route beside it for the bytes of attached files, and keeps nothing between visits but the secret of its [sign-in](#sign-in). A manifest lets the browser install it as an app. There is no service worker, so a new build is never served stale.

It works with the helper, and shows only what that helper has. See [Parts the helper may not have](#parts-the-helper-may-not-have). A [fake helper](#fake-helper) with made-up chats has every part. [API](api.md) lists every message.

## Folders

| Folder in `ui/src` | Holds                                                                                                                                                                                                                                                                             | Rule                       |
| ------------------ | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------- |
| `lib/generated`    | The API's types, written by `pnpm types`                                                                                                                                                                                                                                          | Never edited by hand       |
| `lib/messages`     | A Zod schema for each message and row the helper sends                                                                                                                                                                                                                            | The only place they are    |
| `lib/data`         | The connection, the row store and what keeps them in step                                                                                                                                                                                                                         | No Svelte                  |
| `lib/chats`        | The entries of the chat list, groups, the thread, where a message is in it, the lanes, the sections of a summary, the queue, models, suggestions, attachments, approvals, question forms, times, and the Markdown cleaner                                                         | Plain functions, no Svelte |
| `lib/components`   | Buttons, badges, icons, menus, notices and the chip of an attached file                                                                                                                                                                                                           | Know nothing about chats   |
| `lib/shell`        | The docks, the rules of the layout, the top bar, the chat list panel and the not-connected screen                                                                                                                                                                                 |                            |
| `lib/usage`        | The Usage panel and what it reads from a plan's figures                                                                                                                                                                                                                           |                            |
| `lib/agents`       | The row of an agent with what it lacks, and the notice of a new chat                                                                                                                                                                                                              |
| `lib/mcp`          | The MCP panel                                                                                                                                                                                                                                                                     |
| `lib/changes`      | The Changes panel, the full view and the reader of diffs                                                                                                                                                                                                                          |                            |
| `lib/artefacts`    | The Artefacts panel, the card in the thread, the pane that shows one, the frame for HTML and the answers from it, the small pictures and the gallery                                                                                                                              |                            |
| `lib/chat`         | The chat view and what it draws                                                                                                                                                                                                                                                   |                            |
| `lib/composer`     | The message box, its pickers and lists, and the messages that wait                                                                                                                                                                                                                |                            |
| `lib/requests`     | The cards for an approval and a question                                                                                                                                                                                                                                          |                            |
| `lib/subagents`    | The Subagents panel, the lanes in the thread and the view of answers side by side                                                                                                                                                                                                 |                            |
| `lib/summaries`    | The Summary panel and the summary of a new chat                                                                                                                                                                                                                                   |                            |
| `lib/handover`     | The preview of a handover                                                                                                                                                                                                                                                         |                            |
| `lib/loading`      | What shows while a chat loads                                                                                                                                                                                                                                                     |                            |
| `lib/pageLog`      | What goes wrong in the page, on its way to the [helper's log](logs.md#the-lines-of-a-page)                                                                                                                                                                                        |                            |
| `lib/newChat`      | The new chat screen and its folder picker                                                                                                                                                                                                                                         |                            |
| `lib/trust`        | The question about a folder that would run something                                                                                                                                                                                                                              |                            |
| `lib/desk`         | The Desk                                                                                                                                                                                                                                                                          |                            |
| `lib/outside`      | What a chat from outside jdesk shows beside its thread, and the screen that opens one                                                                                                                                                                                             |                            |
| `lib/archive`      | The archive, a chat's menu and the question before a chat is deleted                                                                                                                                                                                                              |                            |
| `lib/search`       | The search page                                                                                                                                                                                                                                                                   |                            |
| `lib/setUp`        | The set-up check                                                                                                                                                                                                                                                                  |                            |
| `lib/styles`       | Colours, sizes and base styles                                                                                                                                                                                                                                                    |                            |
| `lib/settings`     | The Settings page, and the draft of an MCP server                                                                                                                                                                                                                                 |
| `routes`           | `/` and `/desk` for the Desk, `/new` for a new chat, `/artefacts` for the gallery, `/archive`, `/settings`, `/outside/[id]` for a session that is not a chat yet, `/chat/[id]` for a chat, `/chat/[id]/changes` for its changes and `/chat/[id]/answers` for answers side by side |                            |

```mermaid
flowchart LR
  Socket["RpcSocket: one connection"] --> Client["HelperClient: what to load"]
  Client --> Store["RowStore: the rows"]
  Store --> Bridge["helper.svelte.ts"]
  Client --> Bridge
  Bridge --> Components
  Components -- "openChat, loadOlder" --> Bridge
  Components -- "actions" --> Actions["HelperActions: what a person asks for"]
  Actions --> Client
```

`helper.svelte.ts` is the one place where the data layer meets Svelte. A component that reads `helper.rows` or `helper.status` is drawn again when it changes. Everything a person does goes through `helper.actions`, with one function for each request. `describeProblem` puts a failed request in words.

## Message types

`lib/generated/api.ts` is written from the helper's Rust types, and `pnpm typecheck` fails when it is out of date. Three files in `lib/messages` build on it:

- `rows.ts`, `replies.ts` and `notifications.ts` have the Zod schemas that check what arrives.
- `methods.ts` ties each method to its parameters and to the schema of its reply. `HelperClient.request` takes both from there.
- `contract.ts` compares each schema with the generated type. A column, a reply or a message that the helper sends in another shape is an error in `pnpm typecheck`, which names it.

## Parts the helper may not have

The reply to `hello` names every method that the helper answers. `lib/data/features.ts` ties each part of the interface to one method. `helper.offers` tells whether the helper has it.

| Part                  | Method                 | Without it                                                       |
| --------------------- | ---------------------- | ---------------------------------------------------------------- |
| Ahead start           | `chat.prepare`         | An agent starts when its message is sent                         |
| Archive               | `chat.archive`         | No link, and no menu in a chat                                   |
| Handover              | `chat.previewHandover` | The model picker of a chat lists only its own agent              |
| MCP                   | `chat.servers`         | No MCP panel                                                     |
| Summaries             | `summary.write`        | No Summary panel                                                 |
| Images                | `servers.setImage`     | A server has its mark, and Settings has no "Choose image"        |
| Servers of the agents | `servers.share`        | Settings has jdesk's own servers only                            |
| Outside               | `outside.refresh`      | No refresh button                                                |
| Search                | `search.find`          | The search page finds chats and artefacts, and no messages       |
| Set-up                | `setup.get`            | No section                                                       |
| Report                | `report.get`           | No row for it in the settings                                    |
| Background            | `background.get`       | Settings has no switch for it                                    |
| Subagents             | `chat.subagents`       | No Subagents panel. The lanes in the thread come with the thread |

The helper that comes with this interface has them all. With another one, the addresses `/archive` and `/outside/[id]` say "Not available yet". A panel that is left out keeps its place in the layout.

## Connection

```mermaid
sequenceDiagram
  participant Interface
  participant Helper
  Interface->>Helper: hello
  Helper-->>Interface: version, run and change number
  alt first connection, or another run of the helper
    Interface->>Helper: chats.list, page by page
  else after a lost connection
    Interface->>Helper: changes.since the last change held, page by page
  end
  Interface->>Helper: chat.history for each open chat with no page
  loop while connected
    Helper-->>Interface: changed, stream, gone, behind, heartbeat
  end
```

- `chats.list` brings the chats with their projects, newest segments and turns, and open approvals and questions. It brings the archived chats too, and the sessions from outside that are not hidden.
- The chats are in the order of `activity_change`, the highest first, and of `last_activity_at` where that is the same. A time is only shown, because a clock can jump back. An unopened session has nothing but its time, so it goes in front of the first chat that is older.
- A page holds 100 chats, 60 rows of a chat's history or 200 changes.
- `layout.get` goes out beside `chats.list`. Later layouts arrive in `changed`, like any row. A layout that can't be read counts as none, so the chats still load.
- `behind` means that the helper left messages out. The interface asks for `changes.since` the last change it holds. The messages that come meanwhile are held back and taken after it, as they are during the first load and after a lost connection.
- With no `heartbeat` for 15 seconds the socket is closed and a new one is opened.
- When a socket closes, a new one is tried at once. If that fails too, the interface says so and tries every 2 seconds.
- `helper.readyConnection` is another number after each reconnect, also when it was too short to show. What is read outside the row store, such as the usage figures, is read again then.
- With no chats held, the not-connected screen fills the main area and names the command that starts the helper. With chats held, they stay in view under a line that says the same.
- `wrong_version` in answer to `hello` means that the page is from another version, and it offers a reload.
- `run_id` in the reply to `hello` is new each time the helper starts. When it is not the one held, every row is dropped and everything is loaded again, because an older database may have been put back.

Each message is checked with its schema. A message or a row that fails is reported to the browser's console and dropped, and the other rows in the same message are kept. Rows of a table the interface doesn't draw are skipped.

### Builds

The interface is one script and one stylesheet, by `bundleStrategy` in `vite.config.ts`. The browser keeps both, so no later screen has anything to fetch but fonts. With a file for each screen, Vite shows a screen before its stylesheet has arrived. When that request fails, the screen stays without its styles.

An update replaces the files while a page is open. The page then has all it needs, and goes on until the next click:

- After each new connection `lookForOtherBuild` compares the version of the page with `/_app/version.json`.
- When they differ, the next click on a link loads the page that it leads to from the helper. A file that is on its way to a message box puts that off.
- After `wrong_version` the page loads again at once, unless it was loaded in the last 10 seconds.
- `keepDrafts` saves the text and the files of the message boxes in `sessionStorage` when a page goes, and brings them back.

When the script or the stylesheet doesn't load, the start script in `app.html` loads the page again, once. When the script then fails again, the page says that jdesk did not load, with a button to reload.

### Sign-in

`jdesk open` prints a start address. It gives the browser a cookie, which the page can't read, and leads to `/#page_secret=<64 hex digits>`.

- `keepPageSecret` moves the secret to `localStorage` and takes it out of the address. It runs in `hooks.client.ts`, before SvelteKit reads the address.
- The secret goes with every `hello`, and in the header `X-Page-Secret` of `POST /content`. It is read again for each connection.
- `hello` carries `API_VERSION` from the generated types.
- `not_signed_in` in answer to `hello` shows the "Not signed in" screen. So does a 401 from `fetch("/api")`, which is asked for when a socket is refused before it opens. The interface doesn't try again until the page is loaded again.

## Rows

- Every row has a change number. A copy that is not newer than the one held is dropped, so rows can arrive in any order and more than once.
- Messages, tool calls and subagents are held only for chats that have been opened. Approvals and questions are held for every chat, because `chats.list` brings the open ones for the Desk. Artefacts are too, for the gallery. So are summaries: `chats.list` brings the newest summary of each chat.
- A changed row from before the loaded pages is held and stays out of the thread until its page is loaded.
- `chat.changes` brings every tool call of a chat that changed a file, however old. The Changes panel shows them all, and the thread waits for their page.
- `chat.subagents` brings every subagent of a chat, however old, with its place and without its messages and calls. `chat.history` brings the subagents of the turns in its page.
- `chat.artefacts` brings a chat's artefacts with all their versions, and `artefacts.list` those of every chat, page by page. Neither has a file's content.
- `stream` adds text to a reply at an offset. Text already held is ignored. Text past the end of the copy held is dropped, and the next `changed` brings the whole row.
- A chat's `generation` goes up when the chat is rebuilt or deleted. `gone` says so, or `changes.since` in the row of a rebuilt chat and in `gone` for a deleted one, which is acted on after the last page. `chat.history` is then asked for again. Its newest page also has the older open approvals and the summary. The page takes the place of all the chat's rows but its own, which holds the messages that wait. What is on screen stays until the page is there. `unknown_chat` means that the chat was deleted, and its own row goes too.

## Thread

`buildThread` turns a chat's rows into the list the chat view draws.

- A line marks where the chat starts, where another agent takes over and where jdesk continues a [chat from outside](#chats-from-outside) in a copy. After a handover it shows before the first message to the new agent, and goes from the colour of the agent before to that of the new one.
- A turn is drawn in the order it happened. The finished tool calls between two texts are one line that opens to the calls, and the thoughts between them are one fold in front of it. A call that is still running has its own row with a clock.
- A turn that is running with no call in progress ends with "Working" and its time. One that failed, was cancelled or was cut short says so.
- What a subagent wrote and did is in its [lane](#subagents), where the call that started it was.
- A turn of the kind `summary`, from an older version, shows what the agent wrote and not what it was asked.
- An artefact that the turn made or changed has a card at the end of the turn, at the last version of that turn.
- An approval or a question that waits is a card at the end of its turn. The call it is for is not drawn beside it.
- Once answered, it is one line. The message that an answer was sent as is not drawn beside it. When the turn ends, the line of an approval that was allowed goes, because its call is with the others. A denied one stays.

A prompt is a filled bubble on the right. What the agent says is plain text on the left, and what it did is quiet lines between its texts. A message of more than 15 lines shows its first 12, with "Show more" under them. One that a link led to is whole. Its images stand above the bubble, on the same side. A click on one opens `ImageViewer`, a dialog over the page with the other images of the message beside it. A click on the image there switches between the size of the window and its own.

While an agent starts for a message, the message is drawn as sent, with "Starting" and the agent's name under it. A chat's agent is stopped after a time with nothing to do, so the first message after that waits a few seconds.

A finished reply and a code block each have a Copy button. It shows on hover and focus, and always on a touch screen. A reply is copied as its Markdown, and code without the line break at its end, because a terminal would run it at once. The button says for a moment "Copied", or "Not copied" when the browser refuses.

A step with text opens in place with a click or Enter. It requests its command or input and its output when it opens. The command keeps its line breaks. Output is plain text, with terminal control codes and recognised secrets removed. Each part has its own Copy button. Long output starts with a 32 KiB excerpt, at the end for a command. Show all and Copy output can fetch the whole result. A step without saved text stays a plain row.

Codex streams command output while the command runs. Claude Code reports the output at completion. jdesk also displays any partial output that Antigravity sends over ACP, but live command output from it has not been verified.

A chat opens at its end and stays there while it grows. Scrolling near the top loads the page before, and what is on screen stays where it is. While the end is out of view, "Newest" over the message box leads to it. It has a dot once a row of the chat has changed since then.

The chat list, the Desk, the search page and the archive show the marks of every agent in `chat.agents`, three at most. They share the place of one mark, so every title starts at the same line. The current one is at the lower right.

The title of a chat is heavier and brighter from the end of its turn until the user has seen that, and a screen reader hears "not read". Then `activity_change` is higher than `seen_change`. A chat that another program runs counts as seen.

A chat at work has "Working" and its time as plain text in the list. Only a chat that waits for an answer has a badge.

The row of a chat in the list lights up once, in the agent's colour, when its turn ends while another page is open. `finishedChats` finds these by the state that a chat had before, so a chat that is loaded for the first time doesn't count. With reduced motion nothing lights up.

## Chats from outside

A chat that was started outside jdesk, such as in a terminal, is in the chat list beside jdesk's own. Each agent lists its sessions, and the helper sends one `outside_session` row for each. A session with no `chat_id` is not a chat yet.

```mermaid
stateDiagram-v2
  [*] --> Unopened: the agent lists it
  Unopened --> Shared: the helper reads its messages
  Unopened --> Shared: outside.read
  Shared --> Shared: messages from jdesk and from the other program
  Shared --> Own: outside.fork
```

| State    | In the chat list                                       | In the chat                                                                                    |
| -------- | ------------------------------------------------------ | ---------------------------------------------------------------------------------------------- |
| Unopened | Grey and an icon                                       | Opening it asks for `outside.read`, then shows the chat. Its menu in the chat list archives it |
| Shared   | Grey and an icon while its newest part is from outside | The message box of any chat. The menu has "Continue in a copy"                                 |
| Own      | As any other chat                                      | A line says "Continued in a copy"                                                              |

- `chat.is_shared` is true in the state Shared, and `chat.source` is the source of the chat's newest segment.
- While a shared chat is on screen, `outside.follow` names it, and the helper sends what another program adds. Null stops it. After a lost connection it is sent again.
- A message that is refused with `open_elsewhere` stays in the box. A notice over it says "Open in another program", with "Try again" and "Continue in a copy". When the other program does nothing and can be closed, the main button is "Use it here". It closes that program and sends the message. The notice asks for that when it appears, after each try and every five seconds. The same notice shows for waiting messages that are held as `open_elsewhere`.
- An agent whose sessions can only be loaded, and not followed, has `updated_after_load` on its session. When `updated_at` is later, a line under the top bar offers "Bring it in". The new copy is a new segment, and the old one is hidden.
- Its history has no times, so its tool calls show none.
- When `read_short` is true on a segment, the chat says that its history starts part-way.
- Reading or continuing a chat can start an agent, so it can ask for [trust in the folder](#new-chat).
- The button in the header of the chat list sends `outside.refresh`. An agent that doesn't answer is named.

## Archive

A chat's menu in the top bar archives, restores or deletes it. A chat that works or waits for an answer has to end its turn first.

- An archived chat is out of the chat list and the Desk. It can be read and takes no messages until it is restored.
- A right click on a chat in the list opens the same menu as the three dots beside its title: rename it, copy its folder's path, archive it or delete it. A title that is typed stays until it is emptied, and the agent's own title then comes back.
- "Archived" with "Undo" shows for 6 seconds after a chat was archived, and longer while it is pointed at or has the focus. Chats that are archived meanwhile join it, and "Undo" brings them all back. `passingMessages` shows one such message at a time, in a place that a screen reader follows.
- "Archive" in the left dock lists the archived chats, the last one first.
- Deleting asks first. The helper then sends `gone` for the chat and for each chat that its turns started. The session of a chat from outside gets `hidden`, so it is not listed again.

## Search

`/search` has one field, a bar with the kinds and the filters, and the results. "Search" in the left dock opens it, and so does Ctrl K, which goes to the field when the page is open already.

| Kind      | Found by                  | Where                                                     |
| --------- | ------------------------- | --------------------------------------------------------- |
| Chats     | The title                 | The interface, in the chats and sessions of the chat list |
| Messages  | The text                  | The helper, with `search.find`                            |
| Artefacts | The name, with its folder | The interface, in the rows of the gallery                 |

- "All" has up to 4 chats, 3 artefacts and 20 messages. "Show all" goes to one kind, which has 30 rows and "Show more". That asks `search.find` again with a higher limit.
- With nothing typed, "All" has the 14 most recent chats, "Chats" and "Artefacts" have them all, and "Messages" has the last message of each chat.
- A chat has one row under "Messages": the message that fits best, and how many match.
- The filters are the project, the agent and the time. An agent of a chat or an artefact is any that the chat used. The time of a chat is its last activity, and that of an artefact its newest version.
- An archived chat is not found by its title. Its messages, which say "Archived", and its artefacts are found.
- The counts come once every kind has an answer. The last answer stays while the next one is on its way.
- A snippet comes in pieces, with the matching ones marked. Each piece is drawn as text.

The field is a combobox and each group of results is a listbox. Focus stays in the field. The up and down keys move the chosen row, which `aria-activedescendant` names, Enter opens it and Escape clears the field. When the messages for the text are still on their way, Enter waits for them.

The text, the kind and the filters are in the address, so a link or the way back brings them.

A message leads to `/chat/[id]?message=<id>&position=<number>`. The chat loads older pages until that position is in, then scrolls to the message and marks it. `findLanding` finds the message in the thread. A subagent's message opens its lane. A message that is not drawn, such as what a turn of the kind `summary` was asked, leads to the nearest one before it.

## Set-up check

The section "Set-up" of the settings shows what each agent works with: its instructions file, its skills and its MCP servers. It asks for `setup.get` when the settings open and changes nothing. `/set-up` leads to it.

- `findDifferences` lists what not every agent has.
- An MCP server comes from the agent's own config, or from jdesk when a chat starts. Either way the agent has it, so that is not a difference.
- The screen has what every chat starts with. What a chat's folder adds is not in it.
- When jdesk hands over a server with a token, the screen says that the agent may keep that token in its own files.

## Messages

Enter sends and Shift+Enter starts a new line. With "Send with" set to Ctrl Enter, Enter starts a new line too. On a touch screen Enter starts a new line. Escape leaves the box. In an empty box the up arrow brings back the last message that is loaded, to change and send as a new one. The down arrow empties the box again while that text is unchanged. The text and the files of a message box are kept while another screen is open and when the page loads again, and lost when the tab closes.

In an open chat, Send clears the box and draws the message in the thread while the helper checks it. Once it is accepted, the queue or the thread shows the saved copy. A refusal restores the draft ahead of anything typed since. See [One turn](flows/one-turn.md#a-prompt-in-an-open-chat).

Each message has an ID, a UUID made in the interface. It goes as `prompt_id` with `chat.prompt` and `chat.start`. A retry after a lost reply uses the same ID. The helper leaves out a repeat: `chat.prompt` answers as it did before, and `chat.start` answers with the chat that the first try started. For a new chat only what was typed and picked counts, because the defaults can change between two tries.

At the first letter of a message `AheadStart` asks the helper to [start the agent](chat-states.md#a-start-ahead-of-a-prompt), and once a minute while the user goes on typing. In a new chat another choice after the first letter asks again. A draft that is only opened asks for nothing.

The helper holds the queue. A message sent while a turn runs shows over the box until it is in the thread. Messages sent into the turn share one heading with the agent's name. The first waiting message makes room above the composer. That space stays until the turn ends, so clearing the list does not move the thread down. By the setting "While an agent works" it goes into the turn or waits for its end, and Alt+Enter does the other. The browser keeps the setting, in `lib/preferences.svelte.ts`. An agent that takes no message in a turn gets each one after it. [Chat states](chat-states.md#a-message-for-the-turn-that-runs) has the rules.

```mermaid
stateDiagram-v2
  [*] --> GoesIn: sent into the turn
  [*] --> Waiting: sent for after the turn
  GoesIn --> Sent: the agent starts its next step
  GoesIn --> Waiting: the agent didn't take it
  Waiting --> Sent: the turn ends well
  Waiting --> Held: the turn fails, is stopped or is cut short
  Held --> Sent: Send
  Waiting --> [*]: Remove
  Held --> [*]: Remove
  Sent --> [*]
```

While a turn runs and there is nothing to send, the box has one button, Stop. With text or a file in the box, Send is the main button and a quiet Stop is beside it. `PressGuard` takes no press for half a second after the main button changed, and none that started before that, so a click meant for one is never taken by the other.

`ChatSender` sends every message of the user to a chat. It asks about the folder, puts the message into the turn or in the queue as the settings say. A message that is sent again keeps its ID, so the helper takes it once. `SendObstacles` shows what holds a message up: the question about the folder, or the notice that another program has the chat open.

Stop asks the helper to cancel the turn on screen, by its ID, so a click that comes late can't stop the next turn. With no turn running it sends null, which stops what a turn left in the background. The chat shows "Stopping" until the turn has ended, then "Cancelled".

## Shortcuts

`lib/shortcuts.ts` is one table of keys. The code that acts on a key reads it from there, and so does the list of shortcuts. `?` opens the list when no text field has the focus, and the settings show it too.

- Alt with the down or the up arrow opens the next or the previous chat, in the order of the chat list. Folded groups are passed over, and the ends of the list are where it stops.
- Alt N opens the next chat that needs an answer, also one in a folded group. After the last one it starts again from the top.
- They work while the message box has the focus. A key that is held down moves once.

## Pickers

The message box has one picker each for the model, the effort and the mode. What they list comes from the `options` of the chat's newest segment. The helper gives each agent's options the same names, such as `efforts` for what Codex calls `reasoning_effort`.

- The model picker lists every model under the agent that runs it. The other agents' models come from `agents.list`, which holds what each agent offered in its last session.
- Picking a model of the chat's own agent changes the model. Picking one that another agent runs starts a [handover](#handover).
- In a new chat the picked model decides the agent. An agent that has not listed its models yet offers "Default model". The list is read again when the helper sends `agents_changed`.
- A star, or F on the keyboard, makes a model a favourite. Favourites are the first group. The browser keeps them.
- An agent that offers no effort levels or no modes gets no picker for them.

## Handover

A chat is handed over when a model of another agent is picked. The chat stays one chat, with a segment for each agent.

```mermaid
sequenceDiagram
  participant Interface
  participant Helper
  Interface->>Helper: chat.previewHandover, with the agent and the model
  Helper-->>Interface: the text, the number of hidden secrets and the preview's ID
  Note over Interface: Hand over or Cancel
  Interface->>Helper: chat.handover, with the preview's ID
  alt the text is still the same
    Helper-->>Interface: changed, with the new segment and the chat
  else the chat changed meanwhile
    Helper-->>Interface: error: preview_changed
    Interface->>Helper: chat.previewHandover
  end
```

- [Handover](flows/handover.md) has the helper's side.
- The card shows the exact text, which is the chat's newest summary and its recent turns, and names the company it goes to. Unseen characters are written out.
- The helper replaces each secret with `[secret hidden]` before it sends the preview, so the interface never has it. The card draws those words as a label and says how many there are.
- The preview's ID stands for one text. A yes can't cover a text that was not shown.
- The text goes out with the next message. It is then in the thread, folded under "Handover".
- A chat can't be handed over while a turn runs.
- Until the new agent's session is open, the pickers list what that agent offered in its last one.

## Summaries

"Write" in the Summary panel has the summary model sum up the open chat. The panel says "Writing" from then on, in every window, and says why when none was written. `summaryWork` holds what `summary.work` gave last. Each summary is a new row, and the panel shows the newest one of the chat, with the model that wrote it. It says in how many parts a long chat was read.

`readSummary` splits a summary into Done, Decided and Left. A summary is shown whole when a heading is missing or comes twice, or when there is text before the first one, so nothing in it is left out. A heading can be `## Done`, `**Done**` or `Done:`, alone on its line.

A new chat in a project shows the project's summary over the message box. Decided and Left have a link to the chat that each text is from. The card says how many chats have newer turns. "Update" says first how many chats it sums up and how many turns that takes, and starts after a second click. It starts at once when it takes none. The summary goes out with the first message, unless it is removed. It is then in the thread, folded under "Summary". The helper hides the secrets in a summary when it saves it.

## MCP servers of a chat

The MCP panel has the servers that the open chat has called first, the most called one on top. Each has its [mark or image](mcp-servers.md#marks-and-images), its number of calls, a bar for each turn and its tools. The others are one list, "Not used", or "Ready" when the chat has called none. A server that did not start or needs a sign-in says so.

`turnBars.ts` makes the bars. A chat with more than 40 turns has a bar for each few neighbouring turns, so there are never more than 40. The height is by the calls, on one scale for all the servers. A bar tells its turns and its calls to the pointer and to a screen reader.

The panel asks for `chat.servers` again when the chat's state changes, when a turn starts, and when a tool call starts or ends. It is left out for a chat with no server. "Settings" leads to jdesk's own list. See [MCP servers](mcp-servers.md#the-servers-of-a-chat) for what an agent tells.

## Subagents

A lane holds the work of one subagent. Closed, it has the subagent's title, model, state and time, and one line: what it does now, or the first line of its answer. Open, it has the prompt, the work in the order it came, and the answer. A subagent without a title is named by the first line of its prompt. The call that started it, which has the same `agent_tool_id`, is not drawn beside it.

| Agent       | What it reports                        | What the lane holds                  |
| ----------- | -------------------------------------- | ------------------------------------ |
| Claude Code | A child session, started by a call     | The prompt, the calls and the answer |
| Codex       | A child session, with no call named    | The prompt, the calls and the answer |
| Antigravity | The prompt and the calls, and no reply | The prompt and the calls             |

- An approval or a question of a subagent is a card in the chat, with the subagent's title on it.
- A turn with several lanes shows them as a map or as a list. `laneView` keeps the pick in the browser. Under 560 px there is only the list.
- In the map each lane is a card, joined to the one that started it. `placeLanes` puts a lane one column after its parent, which `parent_subagent_id` names. The main agent has the first column. A card opens its lane under the map.
- The Subagents panel lists every subagent of the open chat, those at work first and then the newest, with the same line as its lane. Of one from before the loaded pages, `prompt_start` and `answer_start` on its row give the title and the line. A link leads to the lane, and loads older pages until its turn is in.

### Children in other agents

An agent can start a whole chat in another agent. The chat it starts is a child: its `child` column names the parent's chat and turn, the prompt and how that prompt is going.

- A child has a lane in the turn that started it, marked with its agent and its model. Its messages are loaded when the lane is opened. "Open chat" leads to the whole chat.
- A child that waits for a place is "Queued".
- A child is not in the chat list or on the Desk. What it asks shows in the parent, and the parent counts as waiting.
- `groupByPrompt` finds the children of one turn that were given the same prompt. "Compare" shows their answers side by side, one column each. On a phone the columns are swiped.
- The Usage panel names the agents of a chat's children. Their tokens are in the usage of their own chats.
- An answer is the last reply of the child's first turn. What is asked in the child later doesn't change it.

A running call and the turn's status use the same height at the end of the thread. When a subagent already shows the status, the space stays empty. A lane row also keeps space for its detail line when the line is empty.

## Commands and file names

`findTypedWord` reads the word at the cursor. A `/` at the start of the message lists the agent's commands. A `/` after whitespace lists only the user's own skills and puts the chosen name in the message as text. Another slash closes the list for paths. An `@` after a space lists the files in the chat's folder.

- With only `/` typed, the commands are sorted by where they come from: the user's own skills, the project's, plain skills, plugins, those of the account, and what is built into the agent. Once more is typed the best match comes first. The user's own skills, the project's and a plugin's each have an icon, and any other command has the agent's logo. The helper reads the source from the marks an agent leaves. Claude marks a skill's source, Codex marks only that it is a skill, and Antigravity marks nothing.
- The arrow keys move, Enter and Tab pick, and Escape closes the list until the next letter.
- A picked command stays in the box, so more can be typed after it. It is sent as the text of a message, such as `/review 12`. Enter sends a command that is typed in full.
- The files are read each time an `@` is typed and filtered in the interface. A picked file is written as `@src/queue.ts`, or `@"docs/night log.md"` when the path has a space.
- A path with a control character, such as a line break, is not listed. It could pass for a line of the message.
- Names and descriptions are drawn as text, with unseen characters written out.

## Attachments

Files are added with the button, by paste, or by dropping them anywhere in the window. Each one is checked and given to the helper at once. The message then names them by hash.

```mermaid
sequenceDiagram
  participant Interface
  participant Helper
  Note over Interface: checkFile reads the bytes
  Interface->>Helper: POST /content, with the bytes
  Helper-->>Interface: the hash
  Interface->>Helper: GET /content/hash, to show an image
  Interface->>Helper: chat.prompt, with each file's hash, name, type and size
```

| Kind                       | Limit   |
| -------------------------- | ------- |
| PNG, JPEG, GIF and WebP    | 5 MB    |
| Text in UTF-8              | 256 KB  |
| Anything else, or no bytes | Refused |

- The kind is read from the bytes. The file's name and the type the browser gives are not used.
- An image is shown from `/content`, before and after sending, because the content policy allows pictures from the app's own address only.
- A paste that holds text as well as a picture pastes the text.
- A message can hold files and no text.

## Approvals and questions

- An approval has a button for each option the agent sent. A plain yes or no is "Allow" or "Deny" when it is the only one of its kind. Any other option keeps the agent's words, because they say how far it reaches.
- Y and N answer the oldest approval in the chat. They work only while its whole card is in view and nothing outside the card has the focus. A card never takes the focus. The letters on the buttons are faint while the keys do nothing.
- The keys wait half a second more after the focus is let go and after any other key, so the rest of a word answers nothing.
- A card takes no answer, by key or by button, for half a second after it appears, moves, changes or becomes the one that the keys answer. A click also has to start on the card after that time, and one that is under way when the card changes doesn't count.
- A command that is longer than its box has the number of lines that are left under it, which scrolls to them. It can be allowed only after both its start and its end have been in view. It can be denied at once.
- Characters that draw nothing or turn the text around them are written out, such as `\u202e`.
- `readForm` reads a question's JSON schema into fields, and `checkAnswer` checks what was filled in before it is sent. It leaves a `pattern` to the helper, because a regular expression from an agent can run for ever. A schema with something the form can't hold, or with two choices of one value, shows only Decline.
- An approval whose options share an ID, or that has none, reads "This request can't be shown". So does any card that fails while it is drawn, and the rest of the page stays. Such a request can only be refused. Its button is "Deny" when the agent sent a clear way to say no, and otherwise "Stop", which stops the turn.
- The first answer wins. A window that was too late shows "in another window" beside the answer that counted, and keeps that line after the turn.

## Settings

`/settings` has a section for each part, in this order: new chats, MCP servers, appearance, agents, alerts, chats, summaries, backups, set-up, shortcuts and the version. The helper keeps all of it for every window, except how the interface looks and what a key does. Those belong to the browser. A change is saved at once, and `settings_changed` has the other windows read it again.

- **New chats:** a model with its effort level, and a mode by its shared name. An effort level belongs to a model, so it can be set only with one.
- **MCP servers:** see [MCP servers](mcp-servers.md). A secret that is set shows as "Set", and an empty field keeps it. A command is written as one line, and a part with a space goes in quotes. `commandLine.ts` splits it. A server's form has its image, which is saved at once. The servers in the agents' own configs are in the same list, each with the marks of its agents and an "Image" button. `serverRows.ts` joins them. "Use in every agent" hands one to [the agents that lack it](mcp-servers.md#servers-of-the-agents). `serverImage.ts` makes the picture square.
- **Agents:** the version, and the name of the plan when it is known. An agent that is missing, too old or not signed in shows the command for it, and "Check" has the helper look again. One that is newer than the version jdesk was tested with names that version. One switch lets chats start [subagents in other agents](flows/cross-agent-subagents.md).
- **Chats:** a limit that an environment variable sets can't be changed here, and names the variable. "Keep the PC awake" is a switch. "Keep jdesk running in the background" shows what Windows says, from `background.get`, and only in the installed copy. See [Operations](operations.md#running-in-the-background).
- **Alerts:** a switch for each kind. See [Alerts](alerts.md).
- **Appearance:** `theme.svelte.ts` keeps the theme in `localStorage` and sets `data-theme` on the root. A script in `app.html` does the same before the first paint. `loadingChoice.svelte.ts` keeps the [loading state](#the-loading-state) beside it. The other choices are each a `Preference` in `preferences.svelte.ts`, under a key of their own in `localStorage`:

  | Key            | Choices                       | What reads it                                                                                |
  | -------------- | ----------------------------- | -------------------------------------------------------------------------------------------- |
  | `textSize`     | Small, Normal, Large, Largest | `--text-scale`, which every font size is multiplied with. The rows of the lists grow with it |
  | `density`      | Comfortable, Compact          | `--row-tightening` for the rows of lists, and `--gap-turn`, `--gap-prompt` and `--gap-step`  |
  | `codeLines`    | Scroll, Wrap                  | `--code-space` and `--code-break`, in code blocks and changes                                |
  | `motion`       | System, Off                   | `base.css`, and `stillness` for what is drawn on a canvas. Off is the same as reduced motion |
  | `clouds`       | On, off                       | `EmptyMain`                                                                                  |
  | `thinking`     | Folded, Open                  | A thought, when it is drawn                                                                  |
  | `sendKey`      | Enter, Ctrl Enter             | The message box                                                                              |
  | `whileWorking` | Send now, Wait for the turn   | The message box                                                                              |

  The first four are on the root as `data-text-size` and so on. The script in `app.html` puts them there too, before the first paint. The last three are in the section Chats. On a phone "Send with" is left out, because Enter starts a new line there.

- **Summaries:** off hides the Summary panel and the card over a new chat. The helper then writes none and leaves them out of a handover. What was written stays. "Summary model" has every model of every agent, and the text of a chat goes to its vendor. "Automatic" has a chat summed up when it goes to sleep.
- **Backups:** the daily backup can be turned off, and "Back up now" makes one all the same. The last one shows why it failed. "Change" opens a field for the folder. The helper checks it, and its reason shows when it refuses. The folder says when `JDESK_BACKUP` sets it, when it is on the same disk as the chats, and which other Windows accounts can open it. After a change the page says once where the old backups are.

## New chat

A new chat takes the folder of the newest chat until another is picked. `startingChoice` gives the model, the effort level and the mode: what was picked for this chat, then the [settings](#settings), then what the newest chat's agent used last. A setting that can't be followed is passed over: a model whose agent is not installed, an effort level with another model, and a mode that the agent doesn't have. That last one gives the mode that asks first. The first message starts the chat.

When no agent can be started, a notice with the command for each one takes the place of the message box. When one is too old, the notice is over the message box. The rows are those of the Settings page, from `lib/agents`.

```mermaid
sequenceDiagram
  participant Interface
  participant Helper
  Interface->>Helper: chat.start
  Helper-->>Interface: error: folder_not_trusted
  Interface->>Helper: folder.inspect
  Helper-->>Interface: what the folder would run
  Note over Interface: Trust or Cancel
  Interface->>Helper: folder.trust, with the list that was shown
  Interface->>Helper: chat.start
  Helper-->>Interface: the chat's ID
```

The question takes no answer for half a second after it appears or moves, as an [approval](#approvals-and-questions) does. A list that is longer than its box has the number of lines that are left under it. The folder can be trusted only after both the start and the end of the list have been in view.

One question is open at a time. A new one answers the old one with a no, so the message box that waits for it is free again.

A message to a sleeping chat asks in the same way, because its folder is checked at each start.

## Desk

The Desk shows each chat that waits for an answer, with the oldest thing it asks, then every chat in a table. The number of waiting chats is on the Desk link, in the page's title and on the taskbar icon, of the installed app and of the [window](window.md#look). The icon of the browser's tab has a dot while there are any. A chat's own title that starts with `(` gets a character with no width in front, so it is not read as the number.

The page tells the helper which chat the user looks at, with `lookedAt` in `lib/shell`. Only `/chat/[id]` counts, and only while the window has the focus. `#open=/chat/<id>` or `#open=/desk` in the address has the page go there without loading again. The window uses it, and `askedPlace.ts` refuses every other place.

An open chat is marked as seen up to its latest change or activity, when its turn has ended or waits and the page is in view.

## Markdown

`MarkdownText` is the only code that turns an agent's text into HTML. It splits the text into its blocks. A reply that arrives grows at its end, so the blocks before the last one are taken from the last time, and the page touches only the last one. Two kinds of code block are drawn by a component of their own:

| Block                        | Drawn as                                   |
| ---------------------------- | ------------------------------------------ |
| ` ```mermaid `               | A Mermaid diagram                          |
| ` ```markdown ` or ` ```md ` | The Markdown in it, as a document in a box |

Each has a button that shows its source. A block is drawn once its closing fence is there, so one that still arrives shows as code. A diagram with a fault shows the fault and its source.

Mermaid is loaded with the first diagram. It draws SVG without a DOM, in `drawDiagram`, and DOMPurify then takes out links, pictures, styles, classes and IDs. The colours are CSS properties, so a diagram follows the theme.

Every other code block stands in an element of its own, where `Markdown.svelte` puts the Copy button. Replies, documents and Markdown artefacts share the same colours. The highlighter and its grammars load in a worker when a closed fence first names a supported language. Its output is cleaned to classed spans before it replaces the escaped text.

The rest `MarkdownText` draws with marked and cleans with DOMPurify, which allows a short list of tags and no attributes but a link's address and a list's first number.

- HTML in a reply is shown as text.
- A reply that can't be drawn, such as one nested too deep, is shown whole as plain text.
- A picture is shown as its description, so nothing is fetched from another address.
- `app.html` turns DNS prefetching off, so the browser doesn't look up a link's host before the link is clicked.
- A link opens only if it is `http` or `https`. Any other link becomes plain text.

## Panels

A panel is one component that draws itself inside `Panel`. There are seven: Chats, Usage, Subagents, Changes, Artefacts, Summary and MCP. Each one sits in the left, right or bottom dock.

| Action           | With the pointer        | With the keyboard or by touch                                               |
| ---------------- | ----------------------- | --------------------------------------------------------------------------- |
| Move to a dock   | Drag the handle         | The handle's menu                                                           |
| Change the order | Drag                    | "Move up" and "Move down" in the menu, or left and right in the bottom dock |
| Fold             | The arrow               | The arrow                                                                   |
| Hide             | The handle's menu       | The handle's menu                                                           |
| Show again       | "Panels" in the top bar | "Panels" in the top bar                                                     |

- A finger drags by the handle only, so the rest of a header still scrolls. Escape puts a dragged panel back.
- A click on a panel's header folds and unfolds it, as its arrow does.
- While a panel is dragged, every dock is open to take it.
- The inner edge of a side dock or of an open artefact changes its width. See [Widths](#widths).
- A line parts the panels of a dock, above each other as well as beside each other.
- The right and bottom docks close when they have no panel to show, and have no button in the top bar then. The left dock stays, because it holds the way to the Desk.
- Subagents, Changes, Artefacts, Summary and MCP belong to the open chat. One with nothing to show is left out and keeps its place, and a page without a chat has none of them. `filledPanels` says which have something. A part that didn't load counts, because its panel has "Retry".
- "Panels" lists what can be shown on the page. The summary is also in it while one can be written, and stays open until another chat is opened.
- Under 1100 pixels the right dock lies under the main area.

### Widths

Drag the edge of a column beside the chat, use the left and right keys on it, or double-click it to put the first width back. The helper keeps the widths with the layout.

- A column can be made as wide as the chat can give. The chat keeps at least 380 pixels.
- `fitColumns` cuts the widths to a smaller window, and the layout keeps the ones it has. The column on the right gives way first, down to its least width, and then the left dock.
- An open artefact starts with 54 % of the room beside the left dock.
- A window with no room for the chat and the artefact shows the artefact over the chat.

### Order of the projects

The chat list is grouped by project, by agent or by state, and the browser keeps the choice. "Recent" is one list in the order of the last activity, with the project on the second line of each chat. A chat that was handed over stands with the agent it runs in now.

With "Group by: Project", a section of the chat list is dragged into another place by its header. The header's menu has "Move up" and "Move down", for the keyboard and by touch. The order is `projects` in the layout.

- A project without a place comes first, by its newest chat. The chats with no project come last until they are given a place.
- A move gives every section that is shown a place. `moveGroup` keeps the places of the projects that have no chat to show now.

### Layout

`layout.ts` holds the rules as plain functions. A panel is always in the list of one dock, also while it is hidden, so it comes back where it was.

```mermaid
sequenceDiagram
  participant Window
  participant Helper
  participant Other as Another window
  Note over Window: The panel moves at once
  Window->>Helper: layout.set
  Helper-->>Window: changed, with the layout row
  Helper-->>Other: changed, with the layout row
  Helper-->>Window: reply
```

- The helper keeps one layout for every window. The last change wins.
- A change made with no connection stays in its window and is sent again every 5 seconds.
- A panel that the helper has nothing for, or that is empty on this page, is in `absent`, which is not saved.
- `readLayout` checks a saved layout. It drops a panel that no longer exists, and puts one that is not named in the dock it starts in.

### Phone

Under 720 pixels there is room for one thing at a time. `/` shows the left dock with the chat list, and any other address fills the screen. "Panels" in the top bar opens the other panels in one column.

A phone uses the same layout. The column has the panels of the left dock, then the right one, then the bottom one. Folded and hidden panels are the same as on a wide screen, and which docks are open has no effect. The chat list always shows on its own screen. "Move up" past the first panel of a dock puts the panel in the dock before it, so a wide screen shows it there too.

## Usage

The panel asks for `usage.get` when it opens, when another chat is opened, and when a turn starts, waits or ends in any chat. While it is open and the page is in view, it also asks once a minute. It asks again when the helper sends `quota_changed`.

The open chat comes first, then each agent's plan. The mark on a plan's bar is how much of its time has passed. A bar that is past its mark runs out before it resets, at the rate so far.

- Each agent's windows are shown as the vendor reports them, with the percent used and when each resets. A bar has the colour of its agent, and is red from 80% on. It slides to a new figure, and has its place at once when it first shows.
- A window is named by its length, such as "5 hours". When an agent has two of one length, the vendor's own labels are used.
- A pool with no figure is shown only when it is used up.
- When a window's reset time has passed since it was reported, its figure is left out until the vendor reports a new one.
- "Updated" is the time of the oldest figure in the panel.
- The open chat shows its context and its tokens by agent. Input counts what was read for the first time, and Cached what came from the cache.
- In a chat, the plans of the chat's agent and of its subagents' agents are open. The others are closed to one line with the highest percentage. A click opens or closes one until another chat is opened. On a page without a chat all are open.
- Antigravity has two pools of models with limits of their own. Each pool is a small heading with its limits under it. A closed plan shows the fullest of its limits, and its tooltip names it.
- Each open plan links to the vendor's page. Antigravity has no usage page, so its link goes to the vendor's site.

## Changes

`groupByFile` lists the files that a chat's finished tool calls changed. A call that failed or was denied changed nothing and is left out.

```mermaid
sequenceDiagram
  participant Interface
  participant Helper
  Interface->>Helper: chat.changes
  Helper-->>Interface: the calls, with each file's path, line counts and hash
  Note over Interface: A file is opened
  Interface->>Helper: GET /content/hash, for each change to it
  Helper-->>Interface: a unified diff
```

- `parseDiff` reads a unified diff. It counts the lines each part's header promises, so a changed line that looks like a header is still read as a line.
- A long change is drawn 500 lines at a time.
- Unseen characters in a path or a line are written out, as in an approval.
- "Show in chat" opens the chat at the call, and loads older pages until the call is among them. For a subagent's call it opens the lane.
- On a phone the list and a file are separate screens.

## Artefacts

An artefact is a file an agent makes to be looked at. The panel lists the open chat's, with the newest first. The gallery at `/artefacts` has those of every chat, by project.

An open artefact is in the address of its chat, as `?artefact=<id>&version=<number>`. Without a version it shows the newest, also when a newer one is made. A card in the thread always names its version.

- `ArtefactColumn` shows it beside the chat at full height. The right dock makes room and comes back when the artefact closes. This is not saved in the layout. "Right dock", and a panel there that is shown from "Panels", close the artefact.
- Its bar has the name, a menu of the versions, "Preview" and "Code" for a page and for Markdown, and a menu with "Scripts", "Open in tab" and "Copy code".
- The small picture in the gallery, the panel or the thread grows into the open artefact, and the artefact shrinks back when it closes. `artefactMotion` gives the picture that was clicked and the open artefact one name, and the browser's view transition does the rest. It waits for the page and not for the content. There is none with reduced motion.
- On a phone an artefact opened from a chat has a screen of its own.
- An artefact opened from Artefacts fills the main area at its own address. Close, Escape and Back return to the tile at the same scroll position. Left and Right move through the gallery in order. Open chat leads to the chat that made the file. The answers dialog names that chat on its Send button.
- Gallery tiles show the top of a web page at a readable scale. A tile near the viewport requests its source and a one-use address. The frame uses the app's colour scheme and has scripts off. A page that fills itself with script keeps the sheet preview.
- The content is fetched when the artefact is opened.

`chooseDisplay` decides how a version is shown:

| Kind       | Shown as                                                    |
| ---------- | ----------------------------------------------------------- |
| `markdown` | Markdown up to 512 KB, text up to 2 MB, then a download     |
| `text`     | Text up to 2 MB, then a download                            |
| `image`    | A picture up to 25 MB, then a download                      |
| `html`     | A page in a [sandboxed frame](#html-artefacts), at any size |
| `other`    | A download                                                  |

## HTML artefacts

An HTML artefact can hold anything an agent read, so it is kept apart from the interface. It is never put in the interface's own page. It is shown in a frame from the helper's second port, which serves artefacts and nothing else.

```mermaid
sequenceDiagram
  participant Interface
  participant API as Helper, first port
  participant Pages as Helper, second port
  Interface->>API: artefact.open, with the artefact and the version
  API-->>Interface: an address that works once
  Interface->>Pages: the frame asks for the address
  Pages-->>Interface: the page, with its sandbox headers
  Note over Interface: Scripts turned off or on
  Interface->>API: artefact.setScripts
  API-->>Interface: changed, with the artefact
  Interface->>API: artefact.open, for a new address
```

Scripts run until they are turned off for that artefact. The choice covers all its versions.

| Layer                                                | Stops                                                                                                              |
| ---------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------ |
| A port of its own                                    | The page having the interface's origin, also if a sandbox fails                                                    |
| `sandbox` on the frame, with at most `allow-scripts` | Scripts, forms, new windows, downloads and moving the window. With no `allow-same-origin`, all storage and cookies |
| `sandbox` in the page's `Content-Security-Policy`    | The same, when the page is in its own tab with no frame around it                                                  |
| `default-src 'none'` in that policy                  | Requests and sockets, to the API as well as to the web. Styles, scripts and pictures have to be in the page        |
| `Connection-Allowlist: ()`                           | WebRTC, name lookups and links, which the policy doesn't cover. Chrome has it from version 152                     |
| `frame-src` in the interface's policy                | The frame going to any address but the second port                                                                 |
| `frame-ancestors` in the page's policy               | Another site showing the page in a frame                                                                           |
| An address with 256 random bits that works once      | Another program finding a page by its address                                                                      |

`allow-same-origin` is never used, because a page that has it could read what the browser keeps for the second port.

"Open in tab" asks for an address of its own, so loading that tab again shows nothing. In a browser without `Connection-Allowlist`, a page in its own tab can still reach an outside address by a link or by moving itself.

### Small pictures of pages

`PagePicture` draws the page itself, 640 pixels wide and scaled down, in a frame of the same kind. The `sandbox` of that frame is empty, so no script runs in it, also when the scripts of the artefact are on. It takes no pointer and no keys.

- Only a picture in view has a page, and no more than 6 at once. `livePictures` gives the next one its turn when one leaves.
- A page over 1 MB has none, and a plain sheet stands in its place.

[Artefacts](artefacts.md#html-pages) has the full headers. `ui/tests/sandbox.e2e.ts` opens a hostile page with scripts off, with scripts on, as a small picture and in its own tab, and checks that nothing gets out.

### Answers from a page

`ArtefactPage` is the frame with what comes out of it. It takes an artefact and a version and needs no open chat. [Artefacts](artefacts.md#answers) says what a page can post.

- `PageFrame` listens to the window of its own frame, and `readPageMessage` checks what it hears.
- `AnswersBar` is the line under the page: the number of answers, "Sent" or "Changed since you sent them", and "View".
- `AnswersView` is a dialog with the exact message and "Send". It sends with `ChatSender`, as the message box does. `PressGuard` holds "Send" back for half a second after the text appears or changes.
- `KeptAnswers` saves the answers half a second after the last change, and when the page closes.

## Look

- Colours are custom properties in `tokens.css`, each with a light and a dark value in `light-dark()`. The theme follows the system until another is picked in the [settings](#settings).
- A font size, and a line height in pixels, is `calc(13px * var(--text-scale))`, so that the text size of the settings reaches it.
- A colour stands for an agent. Each has one, such as `--agent-claude`. What belongs to one agent sets `--agent-colour` once, and its parts read that: the thread, the message box, the card and the badge of the agent that asks, and the bars of a plan. What belongs to no agent, such as the focus ring, has `--accent`, which has no hue.
- The other colours say what something is: the blocks of a turn's work, added and removed lines, the marks of MCP servers, a warning, and `--nearly-full` for a bar.
- Scrollbars are thin and in the colours of the theme, from `base.css`. The page inside an HTML artefact keeps its own.
- Inter and Geist Mono come from Fontsource packages and are built into the app. Both have the SIL Open Font License, which allows bundling.
- Icons are drawn in `Icon.svelte`. An agent is shown by the logo of its models: Claude, GPT or Gemini. The files are in `lib/assets/agents`, and the last two come from LobeHub Icons, under the MIT licence. The logos are trademarks of their owners.
- The app's icons are drawn from `static/icon.svg` with `pnpm --filter jdesk-ui draw:icons`. It also draws the numbers for the window's taskbar icon, in `desktop/icons`.
- `lib/dither` draws the clouds behind an empty main area, as dots of 3 pixels on a canvas at 24 frames a second. They drift. With reduced motion set on the PC, or Motion off, they stand still. "Background clouds" turns them off. Their colour is the theme's `--dots`.
- `lib/loading` draws a chat that loads, in the same dots. See [The loading state](#the-loading-state).

## Content policy

The helper sends the [content policy](auth-and-security.md#content-policy). The build works with one that allows the app's own files, the start script by its hash, and frames from the artefacts port. The fake helper's policy is stricter: it allows one style attribute by its hash, and no other inline style.

Vite is told never to put a small file inside the stylesheet, because the policy blocks `data:` addresses.

## Fake helper

`ui/tests/fakeHelper` serves the API and the built interface from made-up chats, one of them with a reply that grows. Everything else is as in the helper: its methods, rows and errors are typed with the generated types, and it makes the same checks of the sign-in, `Host` and `Origin`. Its agents answer a message by a word in it:

| Word in the message | The turn                                       |
| ------------------- | ---------------------------------------------- |
| `command`           | Asks for approval                              |
| `two commands`      | Asks for two at once                           |
| `long command`      | Asks for a command that hides its end          |
| `twin command`      | Asks for approval with two options of one ID   |
| `broken command`    | Asks for approval in a way that can't be drawn |
| `repeat`            | Asks a question that repeats a choice          |
| `choose`            | Asks a question                                |
| `wait`              | Runs until it is stopped                       |
| `fail`              | Ends badly                                     |
| None of these       | Replies and ends                               |

While a message that starts with `Miss` is played, the fake helper leaves its messages out for two seconds and then sends `behind`.

The connection drops before the first answer to a message that starts with `Drop`.

A slash command, or a message with files, gets a reply that names them. Sonnet 5.6 is offered by two agents. The chat with a script for a title also has a command and a file with one.

The chat "Tide alerts" has changes to three files, one of them by a subagent, tokens of two agents, two subagents and a summary in sections. "Station names" has a summary without them. The first turn of "Station names" has a change of 1,200 lines. The saved layout is kept until the fake helper stops.

The chat "Tide alerts" has an HTML, a Markdown and an image artefact, each with several versions. The chat with a script for a title has an HTML artefact that tries to get out of its frame. HTML artefacts are served from the port after the API's.

"Log service" has a made-up secret, for the preview of a handover. "Oil use" and "Crane folds" have a subagent as Codex and Antigravity report one. In "Bell tower" a subagent and a child both ask for approval. "Fog bell range" has two children with one prompt. "Write" ends with the same summary in every chat, and the one of "Station names" was read in three parts.

A new chat in `~/orchard` with Claude Code asks for trust first. One in `~/granary` does so with a long list. In the chat "Fog bell" another window always answers first. The fake helper is a test tool and is not part of the build.

| Chat or session                      | State                                                                                                                                                     |
| ------------------------------------ | --------------------------------------------------------------------------------------------------------------------------------------------------------- |
| "Net repairs" and "Kites"            | Not chats yet. The title of "Kites" has a script in it                                                                                                    |
| "Gull counts"                        | Found by the first refresh                                                                                                                                |
| "Storm log"                          | Another program writes three more turns while it is open                                                                                                  |
| "Mooring rope"                       | Its history starts part-way, its folder asks for trust when the chat is continued in a copy, and it is open in another program for the first two messages |
| "Folding test"                       | Its newest part is from outside                                                                                                                           |
| "Lantern glass"                      | Continued in a copy                                                                                                                                       |
| "Sail pattern"                       | Its agent has a newer copy                                                                                                                                |
| "Paint for the door", "Ladder rungs" | Archived                                                                                                                                                  |

The made-up set-up has a skill, a server and an instructions file that differ between the agents.

```bash
pnpm fake-helper
```

It takes the token `fake` any number of times. [Operations](operations.md#developing-the-interface) says how to use it with `pnpm dev`.

## The loading state

`ChatLoading` lies over the thread while a chat loads. It draws on a canvas, hides the messages, and lets them in once they are there. A chat that loads within 400 ms shows none of it, because the effect takes half a second to let the messages in. After 4 seconds a line says how long the read has taken.

| Style | While it loads                                                  | When the messages are there                 |
| ----- | --------------------------------------------------------------- | ------------------------------------------- |
| Agent | The agent's logo with a ripple through it                       | Its dots fly to the words                   |
| Tide  | Waves in the agent's colour go up over made-up messages         | The last wave leaves the messages behind it |
| Sand  | Grains fall and pile up into made-up messages, the newest first | The grains sink away as the messages show   |

"Mix" takes the next one each time.

- An effect is a function of the time, in `agentEffect.ts`, `tideEffect.ts` and `sandEffect.ts`. It draws one frame and gives how much of the messages shows.
- `messageShapes` makes the made-up messages from the chat's ID, so a chat has the same ones every time.
- `loadingRun.ts` keeps the wait while a session from outside becomes a chat, because the screen changes then. The animation goes on where it was.
- With reduced motion set on the PC, or Motion off, one still frame shows and the messages appear at once.

## The work of an agent

The tool calls between two texts are one line: a strip, the words for them, and the time from the first start to the last end. A click opens the list. `workStrip.ts` makes the strip.

- Each call is a block. Its colour says what it did: read, edit, run, search, write an artefact or something else. The rows of the list have an icon in the same colour.
- An edit of a file in the chat's artefacts folder counts as "made an artefact" or "changed an artefact", and not as an edited file. `findArtefactWrites` finds them.
- A slow call is wider, by the square root of its time, up to a limit. A call that runs is striped.
- More than 24 calls join with their neighbours of the same kind.
- A chat from outside has no times, so its blocks are all as wide.
