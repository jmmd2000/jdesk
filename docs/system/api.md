---
title: API
tags: [ai_made, jdesk, docs]
---

# API

The helper listens on `127.0.0.1` only. One port carries the interface, the WebSocket and the routes below. [Auth and security](auth-and-security.md) covers the sign-in and the header checks.

At most 128 connections are open at once, WebSockets included. One more waits until another closes. A connection that takes over 10 seconds to send a request's headers, or that is idle for as long between requests, is closed.

## Routes

| Route                  | Needs the cookie                            | Answers                                                                                                                                                                                                                  |
| ---------------------- | ------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `GET /health`          | No                                          | `{ status, version, gitSHA, builtAt }` after `select 1`. 503 with `status: "unhealthy"` when that fails                                                                                                                  |
| `GET /start?token=...` | No                                          | Swaps a one-time token for the cookie and the page secret, and redirects to `/#page_secret=...`. `&to=` names the Desk or a chat to open instead of `/`, and any other place is passed over. 403 for a used or old token |
| `POST /content`        | Yes, and the page secret in `X-Page-Secret` | Keeps the bytes for a prompt or a server's image and answers `{ hash }`. See [Attachments](#attachments)                                                                                                                 |
| `GET /content/<hash>`  | Yes                                         | One content file. An image has its own type, and anything else is `application/octet-stream`. 404 for an unknown hash                                                                                                    |
| `/api`                 | Yes                                         | The WebSocket. 401 with no cookie                                                                                                                                                                                        |
| Anything else          | No                                          | A file of the built interface, or its page when there is no such file                                                                                                                                                    |

A second port shows the pages that agents make. See [Artefacts](artefacts.md#html-pages).

A page can't read why a WebSocket failed. A plain `fetch("/api")` tells it: 401 means no good cookie, 400 or 426 means a good one, and no answer means the helper is not there.

## Messages

Each message is one JSON-RPC 2.0 object in a text frame. Field names are in snake case. `ui/src/lib/generated/api.ts` has the type of every message and row.

The first message must be `hello`. After an error to it, the helper closes the socket. `page_secret` is the secret of the page's sign-in. See [Page secret](auth-and-security.md#page-secret).

### Methods

| Method                  | Parameters                                                                                                  | Result                                                            |
| ----------------------- | ----------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------- |
| `hello`                 | `api_version`, `page_secret`                                                                                | `api_version`, `version`, `run_id`, `change`, `methods`           |
| `chats.list`            | `after`, `limit`, both optional                                                                             | `change`, `rows`, `next`                                          |
| `chat.history`          | `chat_id`, and optional `before`, `limit`                                                                   | `change`, `rows`, `before`                                        |
| `chat.changes`          | `chat_id`                                                                                                   | `change`, `rows`                                                  |
| `chat.subagents`        | `chat_id`                                                                                                   | `change`, `rows`                                                  |
| `chat.artefacts`        | `chat_id`                                                                                                   | `change`, `rows`                                                  |
| `artefacts.list`        | `after`, `limit`, both optional                                                                             | `change`, `rows`, `next`                                          |
| `artefact.open`         | `artefact_id`, `position`                                                                                   | `address`                                                         |
| `artefact.setScripts`   | `artefact_id`, `allowed`                                                                                    | Nothing                                                           |
| `artefact.saveAnswers`  | `artefact_id`, and optional `answers`, `sent_answers`                                                       | Nothing                                                           |
| `changes.since`         | `change`, and optional `limit`                                                                              | `change`, `rows`, `gone`, `more`                                  |
| `search.find`           | `text`, optional `limit`, `project_id`, `agent`, `since`                                                    | `results`, `total`                                                |
| `usage.get`             | `chat_id` or null                                                                                           | `quota`, `chat`                                                   |
| `layout.get`            | None                                                                                                        | `layout`                                                          |
| `layout.set`            | `layout`                                                                                                    | Nothing                                                           |
| `agents.list`           | None                                                                                                        | `agents`                                                          |
| `folder.inspect`        | `folder`, `agent`                                                                                           | `folder`, `runs`, `listed`                                        |
| `folder.trust`          | `folder`, `agent`, `listed`                                                                                 | Nothing                                                           |
| `folder.files`          | `folder`                                                                                                    | `files`, `more`                                                   |
| `chat.prepare`          | `folder`, `agent`, and optional `model`, `effort`, `mode`                                                   | Nothing                                                           |
| `chat.start`            | `folder`, `agent`, `text`, and optional `model`, `effort`, `mode`, `attachments`, `summary_id`, `prompt_id` | `chat_id`                                                         |
| `chat.wake`             | `chat_id`                                                                                                   | Nothing                                                           |
| `chat.prompt`           | `chat_id`, `text`, and optional `attachments`, `prompt_id`, `into_turn`                                     | Nothing                                                           |
| `chat.removePrompt`     | `chat_id`, `prompt_id`                                                                                      | Nothing                                                           |
| `chat.releaseQueue`     | `chat_id`                                                                                                   | Nothing                                                           |
| `chat.cancel`           | `chat_id`, `turn_id` or null                                                                                | Nothing                                                           |
| `chat.setOption`        | `chat_id`, `option`, `value`                                                                                | Nothing                                                           |
| `chat.seen`             | `chat_id`, `change`                                                                                         | Nothing                                                           |
| `chat.previewHandover`  | `chat_id`, `agent`, optional `model`                                                                        | `text`, `hidden_count`, `preview_id`                              |
| `chat.handover`         | `chat_id`, `agent`, `preview_id`, optional `model`                                                          | Nothing                                                           |
| `chat.rename`           | `chat_id`, `title` or null                                                                                  | Nothing                                                           |
| `chat.archive`          | `chat_id`, `archived`                                                                                       | Nothing                                                           |
| `chat.delete`           | `chat_id`                                                                                                   | Nothing                                                           |
| `approval.answer`       | `id`, `option_id`                                                                                           | Nothing                                                           |
| `question.answer`       | `id`, `answer`                                                                                              | Nothing                                                           |
| `summary.write`         | `chat_id`                                                                                                   | Nothing                                                           |
| `summary.work`          | Nothing                                                                                                     | `chats`, `failed`                                                 |
| `project.summary`       | `project_id`                                                                                                | `summary`, `uncovered_chats`, `asked_at`, `problem`               |
| `project.updateCost`    | `project_id`                                                                                                | `chats`, `turns`                                                  |
| `project.updateSummary` | `project_id`                                                                                                | Nothing                                                           |
| `chat.servers`          | `chat_id`                                                                                                   | `servers`, `turns`                                                |
| `outside.refresh`       | Nothing                                                                                                     | `failed`                                                          |
| `outside.read`          | `id`                                                                                                        | `chat_id`                                                         |
| `outside.follow`        | `chat_id` or null                                                                                           | Nothing                                                           |
| `outside.fork`          | `chat_id`                                                                                                   | Nothing                                                           |
| `outside.holder`        | `chat_id`                                                                                                   | `closable`                                                        |
| `outside.close`         | `chat_id`, `holder`                                                                                         | Nothing                                                           |
| `servers.list`          | None                                                                                                        | `servers`                                                         |
| `servers.save`          | `server`                                                                                                    | Nothing                                                           |
| `servers.remove`        | `server_id`                                                                                                 | Nothing                                                           |
| `servers.found`         | None                                                                                                        | `servers`                                                         |
| `servers.share`         | `server`, `agent`, `is_on`                                                                                  | Nothing                                                           |
| `servers.images`        | None                                                                                                        | `images`                                                          |
| `servers.setImage`      | `server`, `hash`                                                                                            | Nothing                                                           |
| `settings.get`          | None                                                                                                        | `settings`, `idle_minutes`, `live_limit`, `older_chats`, `backup` |
| `settings.set`          | `settings`                                                                                                  | Nothing                                                           |
| `backup.setFolder`      | `folder`                                                                                                    | `old_folder`                                                      |
| `backup.run`            | None                                                                                                        | Nothing                                                           |
| `backup.access`         | None                                                                                                        | `others`                                                          |
| `background.get`        | None                                                                                                        | `is_on`, `problem`                                                |
| `background.set`        | `is_on`                                                                                                     | `is_on`, `problem`                                                |
| `screen.set`            | `chat_id` or null                                                                                           | Nothing                                                           |
| `page.log`              | `source` with the build and the browser, and `lines`                                                        | Nothing                                                           |
| `report.get`            | `source` with the build and the browser                                                                     | `text`                                                            |
| `agents.check`          | `agent`                                                                                                     | Nothing                                                           |
| `setup.get`             | Nothing                                                                                                     | `agents`                                                          |
| `outside.archive`       | `id`                                                                                                        | Nothing                                                           |

- **Rows** come as `{ "table": "message", "row": { ... } }`. [Data model](data-model.md) lists the tables.
- **`change`** in `chats.list` and `chat.history` is the change number of the snapshot the page was read from. A client keeps the copy of a row with the higher change number.
- **`run_id`** is new each time the helper starts. A client that sees a different one drops every row it holds and loads again. An older database may have been restored while the helper was stopped, and its change numbers then stand for other rows.
- **`methods`** names every method that the helper answers. A client hides what needs any other one, and doesn't have to try it first.
- **`limit`** is from 1 to 200. It is 50 when left out, and 200 for `changes.since`.
- **`next`** goes back as `after` for the next page, and `before` goes back as `before`. Each is null on the last page.
- **Order.** The `changed` of what a request wrote comes before the reply to it. The requests of one client run side by side, 32 at most, so a later one can be answered first. A client that needs one request to come after another waits for the reply to the first.

`chats.list` gives the chats, archived ones too, the latest activity first. That is the highest `activity_change`, a change number, and a client that sorts the chats goes by it too. Chats with the same number go by `last_activity_at`. After them in `rows` come every project and every session from outside that is not hidden, on the first page only, and what each chat's state is read from: its newest segment, its newest turn with that turn's segment, its newest summary, and its open approvals and questions.

`chat.history` gives a chat's messages, tool calls, approvals and questions, newest first. After them in `rows` come the turns they belong to, with their segments, subagents and usage. A turn that spans two pages comes with both. The newest page also has what the chat's state is read from, as in `chats.list`.

`chat.changes` gives every tool call that changed a file, with their turns and the chat's segments. A call that failed or was refused changed nothing.

`chat.subagents` gives every subagent of a chat, however old, with the turns that started a subagent or a chat, and the chat's segments. What a subagent said and did comes with `chat.history`. Until then `prompt_start` and `answer_start` on its row, and `prompt_start` on its turn's row, say how each text begins, with 300 characters at most.

`chat.artefacts` and `artefacts.list` give artefacts with all their versions. The first gives those of one chat, and the second those of every chat in pages, the one found last first.

`artefact.saveAnswers` keeps what the user filled in on a page, what of it went to the chat, or both. One that is left out stays as it is. Each is a flat list of names with a text, a number, yes or no, or a list of texts. It has at most 200 names and 8 KB of JSON. Anything else gets `bad_params`. See [Answers](artefacts.md#answers).

`changes.since` gives the rows written after a change number, the oldest change first. `change` in the reply is the number to ask from next. While `more` is true, there is another page. One write is never split, so a page can hold more rows than its limit. A number higher than the helper's own gets the helper's own number back with no rows. A client asks only with a number from the same `run_id`.

### What a chat can be asked

A method with nothing to tell replies with `{}`. What it did comes in `changed`. A method that fails has saved nothing.

- **`chat.start`** takes a folder as a full path, or one that starts with `~`. With no `mode`, the chat gets the mode in which the agent asks before it acts. The reply does not wait for the agent. A start that fails later leaves its reason in `chat.last_error`. `summary_id` names a summary that goes to the agent in front of the first prompt.
- **`chat.prepare`** and **`chat.wake`** start an agent [ahead of a prompt](chat-states.md#a-start-ahead-of-a-prompt) that the user types: that of a new chat, and that of a chat that sleeps. The reply does not wait for the agent. A client sends them again once a minute while the user goes on typing, and `chat.prepare` also after another choice. They fail as `chat.start` and `chat.prompt` do, and a client has nothing to say about that.
- **`chat.prompt`** puts the prompt in the queue. It goes out at once when the chat is free, and it wakes a chat that sleeps. In a chat whose queue is held it only waits. With `into_turn` it goes [into the turn that runs](chat-states.md#a-message-for-the-turn-that-runs), if the agent takes it.
- **`prompt_id`** makes both safe to send again when the connection is lost before the reply. It is a UUID in lower case that the client makes, and it becomes the prompt's ID. A second `chat.prompt` with it changes nothing and gets `{}`. A second `chat.start` with it gives the first one's chat. An ID that a prompt of another chat has gets `bad_params`. A prompt that failed was not saved, so its ID can be used again.
- **`chat.releaseQueue`** sends the prompts that are held, and wakes the chat for them.
- **`chat.cancel`** names the turn, so a cancel that comes late can't hit the next one. A null `turn_id` cancels what a turn left running in the background, and stops the agent with it. It also closes a [question that stands](chat-states.md#requests). Work that has ended gets `not_running`.
- **`chat.setOption`** sets `model`, `effort` or `mode`. A chat that is awake asks its agent, which can refuse. A chat that sleeps gets the value at its next start, and takes only one that its last session offered. An effort level that a new model does not have is left out at the start.
- **`chat.seen`** keeps the highest number it was given.
- **`chat.rename`** gives a chat a title of the user's own, of 200 characters or fewer. A null `title` or an empty one goes back to the agent's.
- **`chat.previewHandover`** gives the text that a [handover](flows/handover.md) to another agent would send. **`chat.handover`** hands the chat over, and the text goes out in front of the next prompt. It takes the `preview_id` of the text that the user has seen, and fails with `preview_changed` when the text is another one by now. A model that the agent has not offered gets `bad_params`.
- **`summary.write`** has the summary model write a [summary](chat-states.md#summaries) of the chat, from its record. The reply comes at once, and the summary is a row once it is written. It fails with `nothing_said` for a chat with no message, and with `summaries_off` when the user has turned summaries off. A chat that waits for its summary already is not added again.
- **`summary.work`** gives the chats that are being summed up, the one that is written now first, and the ones whose last summary was not written, each with the reason. `summary_work_changed` says that it has something new to give.
- **`project.summary`** gives the [summary of a project](chat-states.md#the-summary-of-a-project), and how many of its chats have turns that it doesn't cover. `asked_at` is set while a new one is made. `summary_work_changed` says that it is another one.
- **`project.updateCost`** counts the chats that an update sums up first and the prompts that go to the summary model. Nothing is sent. It counts one prompt for the project, and a project with over 300 KB under Done takes more.
- **`project.updateSummary`** starts the update, and its reply comes at once.
- **`chat.archive`** archives a chat or brings it back. An archived chat has no agent running and refuses a prompt with `read_only`.
- **`chat.delete`** deletes a chat for good, with the chats that its turns started: their rows, traces and artefacts. Their content files go with the next [sweep](data-model.md#content-files). `gone` tells every client. The agent's own session is left alone.

`chat.archive` and `chat.delete` end an idle agent first. They fail with `turn_running` while the chat works or waits for an answer.

- **`approval.answer`** takes the `optionId` of one of the approval's options. **`question.answer`** takes `{ "action": "accept", "content": { ... } }` with the form's values, or `{ "action": "decline" }`. The first answer wins, from whichever client, and a later one gets `already_answered`. The answer to a question that has no request goes to the agent as a prompt and wakes a chat that sleeps, so it can fail as `chat.prompt` can.

`chat.start`, `chat.prompt` and `chat.releaseQueue` fail with `folder_not_trusted` in a folder that would make the agent run something that has not been allowed. See [Trusted folders](auth-and-security.md#trusted-folders).

### The waiting prompts

`chat.queue` in the chat's row is the only list of the prompts that wait. Each change to the queue sends the chat's row again. When a prompt is sent, the turn that opens has the prompt's ID. A prompt with `goes_in` is with the agent, which takes it into the turn that runs.

### Agents and their options

`agents.list` gives all three agents. `is_available` is false for one that can't be started on this PC, and `problem` then has the [reason](agents.md#the-users-own-programs), with the command that installs or updates it. `plan` is the name of the plan its account is on, such as `Claude Pro`, and null until the agent has told of it. `options` gives the saved set of models, efforts and modes from the agent. `commands` gives the last known slash commands. `model` and `effort` keep the last chat’s choices while they are still offered. `mode` is the one in which the agent asks before it acts.

`version` is that of the agent itself, and not of its adapter. `tested_version` is the one that jdesk was tested with, and null unless the installed one is newer. `is_signed_in` tells whether its stored sign-in worked when it was last used, and is null before that. `sign_in_command` is what signs it in. **`agents.check`** has one agent open a session with no prompt, to refresh its sign-in, plan and options. It needs a free place among the chats that are awake. For an agent that is missing, it looks for the program again first.

An agent whose offer or sign-in has yet to be checked, or whose saved offer is six hours old, is asked in the background. `agents.list` replies with the saved values. Each check opens a session in an empty folder, sends no prompt and closes it. It takes a place among the [chats that are awake](architecture.md#chats-that-are-awake) and waits for the next `agents.list` when none is free. A failed check is left for six hours or until the helper restarts. A new session updates the saved options when they change. `agents_changed` tells every client when the saved options or account change.

Each agent names its options in its own way. The helper knows an option by its ACP category, so a client always reads `models`, `efforts` and `modes`.

### Attachments

A client uploads each file to `POST /content` first, and names it in the prompt with the hash it gets back.

| File                      | Limit         |
| ------------------------- | ------------- |
| PNG, JPEG, GIF or WebP    | 5 MB          |
| UTF-8 text                | 256 KB        |
| Anything else, or nothing | None is taken |

The helper reads the type from the bytes. The upload fails with 413 for a file that is too large, 415 for the wrong kind and 400 for an empty one. The `mime_type` and `size` that a client sends with a prompt are replaced by what the helper reads. A prompt takes 20 attachments, and may then have no text.

An upload that no row names is kept for a day. After that a prompt with it gets `content_missing`.

The agent gets an image as an ACP image, and a text file as an embedded resource with the address `attachment:///<name>`.

### Folders

A folder is a full path, or one that starts with `~`.

- **`folder.inspect`** lists what the folder would make the agent run. `listed` stands for exactly that list.
- **`folder.trust`** allows it. It fails with `folder_changed` when the folder has another list by now.
- **`folder.files`** gives paths from the folder. In a git repo they are the files that the repo has or does not ignore. Elsewhere hidden folders and `node_modules` are left out. A link that leads out of the folder is left out everywhere. The list stops at 5,000 files, and `more` is then true.

### Settings

What the user has chosen for every window.

- **`settings.get`** gives `settings` as they were saved, and the two limits that count now. A limit names the environment variable that sets it, and that variable wins over the settings. `backup` has the folder of the daily backup, how much is in it, its free space, when the last one was made and why it failed. `older_chats` says how many of the chats from outside are read, and is null until the agents have been asked for them. `older_chats` has how many of the chats from outside are read, and is null until the agents have been asked for them.
- **`settings.subagents_in_other_agents`** is null until the user has set it, which counts as on.
- **`settings.set`** replaces them all and counts at once, also for the chats that are awake. A limit out of range gets `bad_params`. `settings.new_chat` is for the client: it puts it in `chat.start`, and the helper adds nothing to a chat by itself. `settings.alerts` has a switch for each kind of [alert](alerts.md), and `settings.keep_awake` is for staying awake. All are on until they are turned off.
- **`screen.set`** names the chat that the user looks at: on screen, in a window with the focus. No alert comes for it. Null means none. It counts until the connection closes.
- **`page.log`** puts what went wrong in a page in the [helper's log](logs.md#the-lines-of-a-page). It takes 1 to 20 lines at once, and 60 in a minute from one connection. More are left out.
- **`report.get`** gives the text of a [report](logs.md#the-report). It can take half a minute, because Windows is asked too.
- **`backup.setFolder`** has the backups go to another folder, once it has passed the checks. `folder` is a Linux path or a Windows one, and null is the one inside the data folder. A folder that can't be used gets `backup_folder_refused`, with the reason in words.
- **`backup.run`** makes a backup, also with the daily one off. The reply comes at once. `is_running` in `settings.get` says how it goes, and `settings_changed` that it has started or ended.
- **`backup.access`** gives the other Windows accounts that can open the folder. It is null when that can't be told.
- **`background.get`** tells whether Windows has the task that keeps jdesk running. `problem` says why the task holds no session. **`background.set`** adds the task or takes it away, which can take half a minute, and gives the same reply. Only the installed copy lists the two methods in `hello`. A failure gets `background_failed`, with the reason in words.

### MCP servers

jdesk's own list, and the servers in the agents' own configs. See [MCP servers](mcp-servers.md) for what an agent gets of it.

- **`servers.list`** gives the servers in the order they were added. The `value` of a secret is null.
- **`servers.save`** adds a server, or replaces the one with the same `id`. The client makes the ID of a new one. A `value` of null keeps the text that the server has under that name. A server that can't be used gets `bad_params` with the reason in words.
- **`servers.remove`** takes one off the list. One that is not there changes nothing.
- **`servers.found`** reads the user's own config of each installed agent and gives its servers in the order of their names. `agents` has a server, `listed_id` is the same one on jdesk's list, and `has_token` tells of a secret. `sharing` is `on` or `off`, or why it has no switch: `not_needed`, `name_taken`, `needs_sign_in`, `missing_variable` or `unsupported`. No address, command, header or variable is in it.
- **`servers.share`** hands a server that `agent` has to the agents that lack it, or stops that. One that can't be handed on gets `bad_params`.
- **`servers.images`** gives the images that servers have, each as `server`, a name, and `hash`, its content file.
- **`servers.setImage`** gives the servers of a name an uploaded image. A `hash` of null takes it away. The name doesn't have to be on the list. A file that is not a PNG, JPEG, WebP or GIF, or is over 1 MB, gets `bad_params`, and a hash with no file gets `content_missing`. See [marks and images](mcp-servers.md#marks-and-images).

`chat.servers` gives the servers of one chat, with how often it has called each tool, and in which turns. See [the servers of a chat](mcp-servers.md#the-servers-of-a-chat).

### Usage figures

`usage.get` gives the newest figure of each meter of each plan, and what one chat has used. An agent whose figures are old is asked for them in the background, and `quota_changed` follows. See [Agents](agents.md#quota-1). `context_used` and `context_size` are of the chat's newest turn that has them. `tokens` adds up every turn, by agent. `input` counts what was read for the first time, also what was then written to the cache. `cached` counts what came from the cache.

### Chats from outside

A session that jdesk did not start is an `outside_session` row. Its `chat_id` is null until it is a chat. [Chats from outside](flows/outside-chats.md) has the steps.

- **`outside.refresh`** asks each agent for its sessions. `failed` names the agents that did not answer.
- **`outside.read`** brings a session in as a chat, or brings in what is new in it. `id` is that of the session's row.
- **`outside.follow`** keeps one chat in step with its session, for as long as the connection is open. Each connection follows one chat, and null ends that.
- **`outside.archive`** archives a session that is not a chat yet. It becomes one.
- **`outside.fork`** goes on with a chat in a copy of its session. `chat.is_shared` is false from then on. It fails with `bad_params` for a chat that is not in such a session.
- **`outside.holder`** names the program that has the chat's session open, when it can be closed. `closable` is null for any other. See [Closing the other program](flows/outside-chats.md#a-prompt).
- **`outside.close`** closes the program that `outside.holder` named. It fails with `open_elsewhere` when that one can't be closed any more, and with `not_closed` when it stays.

A chat takes a prompt as any other does, and it goes into the session itself. `chat.is_shared` is true as long as the chat is in the session that another program started. `chat.prompt`, `chat.releaseQueue` and the answer to a question that stands fail with `open_elsewhere` while another program has it open. `outside.read` and `outside.fork` fail with `folder_not_trusted` as `chat.start` does, but a session that can be read without opening it needs no trust.

### The set-up check

`setup.get` tells what the user has set up in each agent that is installed. It reads the agents' own files at each call and changes nothing. [Agents](agents.md#the-users-set-up) names the files.

| Field          | Holds                                                                                                                                                           |
| -------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `instructions` | The `path` of the user's own instructions, and a `state`: `ok`, `missing`, or `differs` when the text is not that of the first agent that has one               |
| `skills`       | The names of the user's own skills                                                                                                                              |
| `servers`      | The `name` of each MCP server, and where it is `from`: `agent` for the agent's own config, `jdesk` for one that jdesk hands over. `has_token` is for the latter |

No text of a file is in the reply, and neither is an address, a header or a variable of a server.

### Search

`search.find` looks for messages of the user and of the agents that have every word of the text, in any order. The last word may be the start of a longer one. See [Search](data-model.md#search) for what a word is. An empty text gives the last message of each chat. Titles are not searched, because a client has them all.

- `project_id` keeps to one project's chats, and `agent` to what was said in that agent's part of a chat. `since` keeps to the turns that started at that time or later.
- `results` has the chats with a match, archived ones too, the newest `hit` first. `limit` is how many, from 1 to 10,000. `total` is how many match without the limit.
- `count` is how many messages of the chat match, and `hit` is the one that fits best by the ranking of FTS5. With an empty text, `count` is 1.
- `snippet` is the words around the match in pieces, with `is_match` true for those that match. With an empty text it is the start of the message. Secrets are hidden in it.
- `at` is when the message's turn started.

### Messages from the helper

| Method                 | Parameters                        | Meaning                                                                                                                        |
| ---------------------- | --------------------------------- | ------------------------------------------------------------------------------------------------------------------------------ |
| `changed`              | `change`, `rows`                  | One write. Each row is whole, as it is after the write                                                                         |
| `stream`               | `id`, `offset`, `text`            | New text of a message that is still being written. See [Text as it is written](#text-as-it-is-written)                         |
| `gone`                 | `chat_id`, `generation`, `change` | The chat was rebuilt or deleted. See [A new generation](#a-new-generation). The `changed` of the write comes next              |
| `behind`               | None                              | The client missed messages. It asks for `changes.since` the last number it had before this                                     |
| `agents_changed`       | None                              | `agents.list` has something new to give                                                                                        |
| `quota_changed`        | None                              | The figures of a plan in `usage.get` are new                                                                                   |
| `settings_changed`     | None                              | `servers.list`, `servers.found`, `servers.images` or `settings.get` has something new to give, also while older chats are read |
| `summary_work_changed` | None                              | `summary.work` has something new to give                                                                                       |
| `heartbeat`            | None                              | Sent every 5 seconds                                                                                                           |

A client may be 256 messages behind before it gets `behind`.

### Text as it is written

`stream` carries the new text at the end of one message. `id` is the message's ID. `offset` is where the text starts, in UTF-16 units, as JavaScript counts a string's length. The message's row has come before in a `changed`, and the row is saved with its newest text about four times a second.

A client adds the text when `offset` is the length of the text it holds. Otherwise it leaves the message out, and the next `changed` brings the whole row.

A message over 256 KB keeps only its start in the row, with `text_bytes` set. Its `stream` messages go on, and a client that wants the whole text reads the content file once `final` is true.

### A new generation

A chat's `generation` goes up when the chat is rebuilt or deleted. A client learns of it from `gone`. One that was away learns of it from `changes.since`: from the row of a chat that was rebuilt, and from `gone` in the reply for one that was deleted. It then does two things, in this order:

1. It drops the rows it holds of that chat, except the chat's own row.
2. It asks for `chat.history` again. `unknown_chat` means that the chat was deleted, and its own row goes too.

The second step is always needed. The rows of the rebuild may be written before the generation goes up, so the client may have had them already and dropped them in the first step. They don't come again.

In `changes.since`, the client takes every page first, and then does this once for each such chat.

### Errors

An error has a JSON-RPC number, a message in words and a stable `data.code`.

| `data.code`             | Number | Meaning                                                                           |
| ----------------------- | ------ | --------------------------------------------------------------------------------- |
| `bad_request`           | -32600 | Not a JSON-RPC request                                                            |
| `unknown_method`        | -32601 | No such method                                                                    |
| `bad_params`            | -32602 | A parameter is missing, unknown or out of range                                   |
| `internal`              | -32603 | The helper failed. Its log has the reason                                         |
| `hello_first`           | -32000 | The first message was not `hello`. The socket closes                              |
| `wrong_version`         | -32000 | The API versions differ. The text names both. It closes                           |
| `not_signed_in`         | -32000 | The page secret is missing or wrong. It closes, and the user signs in again       |
| `unknown_chat`          | -32000 | No such chat                                                                      |
| `unknown_request`       | -32000 | No such approval or question                                                      |
| `agent_unavailable`     | -32000 | The agent is not installed on this PC                                             |
| `agent_not_ready`       | -32000 | The agent is installed and can't be started as it is. The message says what to do |
| `option_refused`        | -32000 | The agent did not take the model, the effort level or the mode                    |
| `agent_failed`          | -32000 | The agent did not do what `agents.check` asked. The message has the reason        |
| `folder_missing`        | -32000 | No such folder                                                                    |
| `folder_not_trusted`    | -32000 | The folder would make the agent run something that has not been allowed           |
| `folder_changed`        | -32000 | The folder's list is not the one that was shown                                   |
| `content_missing`       | -32000 | An attachment or the content of an artefact is not in the store                   |
| `unknown_artefact`      | -32000 | No such artefact, or no such version of it                                        |
| `live_limit`            | -32000 | As many chats as may be awake are working                                         |
| `low_memory`            | -32000 | Too little memory is free to start an agent                                       |
| `not_running`           | -32000 | The work to cancel has ended                                                      |
| `already_answered`      | -32000 | The request has an answer, or its turn has ended                                  |
| `not_closed`            | -32000 | The program that has the chat's session open did not close                        |
| `not_queued`            | -32000 | The prompt has left the queue                                                     |
| `preview_changed`       | -32000 | The text of the handover is not the one that was shown                            |
| `turn_running`          | -32000 | The chat works or waits for an answer                                             |
| `summaries_off`         | -32000 | Summaries are off in the settings                                                 |
| `backup_folder_refused` | -32000 | The folder can't take the backups. The message says why                           |
| `background_failed`     | -32000 | Windows did not add, take away or show the task. The message says why             |
| `nothing_said`          | -32000 | The chat has no message, so there is nothing to sum up                            |
| `session_gone`          | -32000 | The agent no longer has the session from outside                                  |
| `open_elsewhere`        | -32000 | Another program has the chat's session open, or nothing could tell                |
| `read_only`             | -32000 | The chat is archived, so it takes no prompt                                       |

## Types

The Rust types in `crates/jdesk-core/src/` are the source, most of them in `api.rs` and `record.rs`. `pnpm types` writes the TypeScript copy with the `ts-rs` crate, and `pnpm typecheck` fails when the two differ.

The copy can't say everything. It has no whole numbers or ranges, only `number`. JSON that jdesk passes on is `JsonValue`. `RequestMessage` and `ReplyMessage` don't tie a method to its parameters and result, so `Methods` lists the pairs.

`API_VERSION` in `api.rs` goes up when a change breaks an older interface.

## Step text

`GET /tool-calls/<id>` gives the command or input, an output excerpt and whether more exists. Add `?all=true` to read the whole output. Only a signed-in client can read it. Both parts are text with terminal control codes and recognised secrets removed. The thread carries a flag that says whether a step has text. It leaves out the text and its content hashes.
