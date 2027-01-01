---
title: Data model
tags: [ai_made, jdesk, docs]
---

# Data model

The record is one SQLite file, `jdesk.sqlite`. The tables are `STRICT`, so a column refuses a value of the wrong type, and foreign keys are on.

```mermaid
erDiagram
  chat ||--o{ segment : has
  segment ||--o{ turn : has
  turn ||--o{ message : has
  turn ||--o{ tool_call : has
  turn ||--o{ approval : has
  turn ||--o{ question : has
  turn ||--o{ subagent : has
  turn ||--o{ usage : has
  chat |o--o{ chat : "started by"
  chat ||--o{ queued_prompt : has
  chat ||--o{ summary : has
  project |o--o{ chat : groups
  chat |o--o| outside_session : "read from"
  chat ||--o{ artefact : has
  artefact ||--|{ artefact_version : has
  turn |o--o{ artefact_version : "ran at"
  content }o..o{ message : "named by"
  content }o..o{ tool_call : "named by"
  content }o..o{ artefact_version : "named by"
```

A message, tool call, approval, question or subagent also names its chat, so a page of a chat is read without a join.

## Shared columns

| Column     | Meaning                                                                                                    |
| ---------- | ---------------------------------------------------------------------------------------------------------- |
| `id`       | Text                                                                                                       |
| `change`   | The number of the write that last touched the row. One number runs through every table                     |
| `extra`    | A JSON object, for fields an agent sent that have no column                                                |
| `position` | In `message`, `tool_call`, `approval` and `question`: the place in the chat's thread, which the four share |

In `segment`, `position` counts within the chat. In `turn` it counts within the segment.

`content`, `backup_file`, `backup_folder`, `deleted_chat`, `deleted_session`, `folder_trust`, `quota`, `account`, `offer`, `settings`, `server_image`, `shared_server`, `project_summary` and `meta` have none of these, and no client gets their rows. `layout` has an ID and a change number only, and `summary` has no `extra`.

Times are UTC milliseconds. A yes or no is stored as 1 or 0. Lists and objects are stored as JSON text.

## Row IDs

| Row                              | ID                                                                                             |
| -------------------------------- | ---------------------------------------------------------------------------------------------- |
| Made from a line the agent sent  | The segment's ID, the line's number and the table's name                                       |
| Turn that a prompt opened        | The queued prompt's ID                                                                         |
| Prompt that carries an answer    | The question's ID, then `-answer`                                                              |
| Message that holds a sent prompt | The queued prompt's ID, then `-message`                                                        |
| Summary                          | A random UUID. One from an older version has the ID of the turn that wrote it, then `-summary` |

The same lines always give the same IDs. A line's number is its number in the segment's trace.

A chat, a segment, a project, an artefact and a version get a random UUID.

## Tables

| Table              | One row for each                                                                                                               |
| ------------------ | ------------------------------------------------------------------------------------------------------------------------------ |
| `chat`             | Chat                                                                                                                           |
| `segment`          | Stretch of a chat in one agent session                                                                                         |
| `turn`             | Prompt and the work that follows it, or work the agent started by itself                                                       |
| `message`          | Message from the user or the agent, thought, or handover text                                                                  |
| `tool_call`        | Tool call                                                                                                                      |
| `subagent`         | Subagent a turn started                                                                                                        |
| `approval`         | Permission the agent asked for                                                                                                 |
| `question`         | Question the agent asked. It has the columns of `approval`                                                                     |
| `summary`          | Summary of a chat                                                                                                              |
| `project_summary`  | Project with a summary                                                                                                         |
| `outside_session`  | Session that an agent lists and jdesk did not start. See [Chats from outside](flows/outside-chats.md)                          |
| `usage`            | Turn's context size, tokens and cost                                                                                           |
| `queued_prompt`    | Prompt that waits to be sent. The row goes when it is sent or taken out of the queue. A client reads the queue in `chat.queue` |
| `project`          | Git repo that chats work in                                                                                                    |
| `artefact`         | File that an agent made to be looked at. See [Artefacts](artefacts.md)                                                         |
| `artefact_version` | Content that such a file has had                                                                                               |
| `layout`           | Layout of the interface's panels. There is one                                                                                 |
| `account`          | Agent, with the name of the plan its account is on, and whether its stored sign-in worked when it was last used                |
| `offer`            | Agent, with the last options it offered and when it was checked                                                                |
| `quota`            | Meter of an agent's plan, with its newest figure                                                                               |
| `settings`         | What the user has chosen for every window, as JSON. There is one                                                               |
| `folder_trust`     | Folder and agent, with a hash of what the user allowed it to run                                                               |
| `deleted_chat`     | Chat that was deleted, with the change number of that write                                                                    |
| `deleted_session`  | Agent's session that a deleted chat ran in                                                                                     |
| `content`          | Content file, with its size, when it was first seen and when a client last uploaded it                                         |
| `backup_file`      | Content file in a backup folder, with its size and the date of the newest daily copy that names it                             |
| `backup_folder`    | The folder that the user chose for the daily backup. It has one row at most                                                    |
| `server_image`     | The name of an MCP server, with the hash of the image that the user gave it                                                    |
| `shared_server`    | MCP server of an agent that is switched on for every agent, with the agent whose config it is read from                        |
| `meta`             | Value the helper keeps about itself: the change number, and when it last did a job                                             |

`crates/jdesk-core/src/record.rs` describes every column. `crates/jdesk-store/src/migrations/` has the SQL.

Fixed sets of values, such as a turn's `status`, are checked when a row is written. The `kind` and `status` of a tool call and the `state` of a subagent are kept as the agent sent them. The helper adds two values of its own: `cut_short`, for a call or a subagent whose agent stopped first, and `cancelled`, for a call that still ran when its turn was cancelled.

Some fields of a row are read from other tables with it: `chat.agent`, `chat.agents`, `chat.source`, `chat.is_shared`, `chat.queue`, `chat.turn_started_at`, `subagent_title` in `tool_call`, `approval` and `question`, and `subagent.parent_subagent_id`, `subagent.model` and `subagent.effort`, which come from the `extra` of the subagent. `position`, `prompt_start` and `answer_start` of a subagent and `prompt_start` of a turn come from the messages and calls. The recorder writes a subagent's row again when a message of it ends, so a client gets them.

**Children.** A chat that another chat started names it in `parent_chat_id`, with the turn in `parent_turn_id`. `chat.child` is then what was asked and how the chat's first turn goes, and null for any other chat. While a child waits for an answer, `chat.state` of its parent says so too, and the parent's row is sent again when that changes. `status` there is `running` also while the child waits for a place. A child that never got to its first turn is `failed`, `cancelled` or `cut_short` by its `last_error` and `queue_held_reason`. The title that the parent gave is in `title_by_user`, so the agent's own doesn't replace it.

`chat.activity` is one line on what the chat does or did last: the title of the newest tool call, or the first line of the newest reply. A subagent's work does not show there, and neither does a summary.

`approval.kind`, `title`, `command` and `locations` are those of the tool call, as they were when the agent asked. `command` is set only for a call of kind `execute`.

`tool_call.diffs` has the changes the agent sent. They count only when `status` is `completed`. An agent sends the text before and after, and `RecordWriter` makes a unified diff of the two. The agent may send a part of a file. The line numbers are then right when it also gives the place of that part, and count from 1 when it does not.

`summary.raw` is what the model wrote, with secrets hidden. `agent` and `model` say who wrote it. `last_turn_id` is the newest turn that had ended by then, and stays in the helper. A rebuild of the chat leaves its summaries alone.

`project_summary.chats` is a JSON list with what each chat's summary says under Decided and Left, and the IDs of the chat and of that summary.

`segment.handover_text` is a text that goes to a new session before its first prompt, when the user has seen it. It stays in the helper, and goes from the row once it has been sent.

`segment.servers` has the MCP servers that the agent last started with. It stays in the helper, and `chat.servers` gives its names.

`segment.introduction` has a hash of the [introduction](agents.md#the-introduction) that the session has been given. It stays in the helper.

A `quota/status_update` replaces every meter of the pools it is about.

`usage.tokens` holds the counts of the whole turn under `total`. `usage.cost` is what the session has cost up to that turn, as the agent gives it.

A text inside `extra` is cut after 4 KB, and its full length follows. The trace has the whole of it.

`chat.state`, `chat.queue_held` and `chat.queue_held_reason` are explained in [Chat states](chat-states.md).

`question.request_id` is null for a [question that stands](chat-states.md#requests). A rebuild keeps what became of such a question, because the user can close it while the chat sleeps and there is no trace of that.

**Projects.** `chat.project_id` is set when the chat is made, and is null in a folder outside any repo. `project.remote` is the repo's remote address as `host/path`, which is the same for its SSH and HTTPS forms and has no user name or token in it. Two copies of a repo with one remote are one project. A repo with no remote is known by its path, and stays the same project when it gets a remote. A `git worktree` belongs to the repo it was made from. `chat.project_id` has no foreign key.

## Writes

Only the writer thread writes. A write is a list of up to 200 patches. A patch names a table, a row's ID and the fields to set. A row that does not exist is created. The patches apply in order, all or none. `extra` is merged into what the row holds, objects inside objects too. Every other field is replaced.

Each write raises the change number by one and stamps every row it touches. The rows are read back and checked against their Rust types before the write is kept. A row that names a content file the store does not have is refused.

A write that changes a queued prompt also stamps the prompt's chat and gives the chat's row to clients.

A patch that changes a chat's `generation` also sends `gone` to every client.

`RecordWriter` stands in front of this for a chat's own writes. It moves large content into files, holds the text of each message still being written, and marks what is left running as cut short.

**A deletion.** The rows of a chat go in one write, with those of the chats that its turns started. `deleted_chat` keeps each ID, so a client that was away learns of it, and so that files which a stop of the helper left are deleted at the next start. `deleted_session` keeps the agents' sessions.

## Content files

A large field is a file named by its SHA-256 hash, at `content/ab/cd/<hash>`. The row keeps the hash. Rows with the same content share one file.

| Field                        | In the row                                       | In a file              |
| ---------------------------- | ------------------------------------------------ | ---------------------- |
| Tool call's input and output | Up to 4 KB. A longer one leaves its first 4 KB   | The whole, over 4 KB   |
| Message text                 | Up to 256 KB. A longer one leaves its first 4 KB | The whole, over 256 KB |
| Diff of a change             | Never                                            | Always                 |
| Version of an artefact       | Never                                            | Always                 |
| File sent with a prompt      | Never                                            | Always                 |
| Image                        | Never                                            | Always                 |
| Image of an MCP server       | Never                                            | Always                 |

`message.text_bytes` is set when the row holds only the start of the text.

A message still being written stays in its row up to 256 KB. Past that, the whole text goes to a file in `spool/`, and each new piece is added to it. When the message is complete, the file is hashed and moved to `content/`. A spool file that a crash left is moved there at the next start.

An image that is not valid base64 is left out. The trace has what the agent sent.

**Order.** A file is written under another name, saved to disk and renamed. Its `content` row follows, then the row that names it. So a crash can leave a file that no row names, and never a row that names a missing file.

**Sweep.** One sweep deletes. It removes a file that no row names and that was last saved over an hour ago. A file that a client uploaded is left for a day, because it may belong to a prompt that is still being written. A save of content that already has a file sets the file's time to now. A lock keeps a save and a sweep apart. The helper runs the sweep once an hour.

## Search

`search.sqlite` is an index of what the user and the agents said, made with SQLite's FTS5. What an agent thought and the text of a handover are not in it.

- The connection that writes has it attached. Triggers on `message` change it in the same write as the row. A message is indexed once it is complete.
- Secrets are hidden before a text is indexed, so the file has none and a secret can't be looked for.
- Only what is in the message's row is indexed. That is the first 4 KB of a message over 256 KB.
- A word is a run of letters and digits, and its case and accents don't count. `src/list.rs` means three words in a row.

`search_progress` has the change number up to which every message is in the index. SQLite saves the two files one after the other, so a crash can leave the index behind. When the database is opened, the index gets what it lacks. It is made anew when it is missing, broken, of another version or ahead of the database, as after an older database was put back. No backup has it.

## Traces

The raw lines of a segment are kept in `trace/<chat>/`. Only the owner can read them.

| File                  | Holds                                                         |
| --------------------- | ------------------------------------------------------------- |
| `<segment>.jsonl`     | Lines since the chat last woke. New lines go at the end       |
| `<segment>.jsonl.zst` | The lines before that, compressed when the chat went to sleep |

A line that hands MCP servers to an agent has only their names, and the tokens of the servers are hidden in every line. See [MCP servers](mcp-servers.md#secrets).

Each line is a JSON object:

| Field       | Meaning                                                                                                   |
| ----------- | --------------------------------------------------------------------------------------------------------- |
| `number`    | The line's number in its segment                                                                          |
| `at`        | The wall clock, in UTC milliseconds                                                                       |
| `since`     | The steady clock, in milliseconds                                                                         |
| `direction` | `to_agent`, `from_agent`, `stderr` for the agent's error output, or `helper` for an event of the helper's |
| `adapter`   | The agent's adapter and its version                                                                       |
| `line`      | The line itself                                                                                           |

A `helper` line holds the event, the state that a rebuild can't work out by itself, and the agent's last line that the chat had taken in before it. An event that a line of the agent made has the time of that line, in its rows too.

A last line that a crash cut off is left out by the reader, and removed when the trace is next opened. A line that a crash left in both files is read once.

Lines are not saved to disk one by one, and the rows made from them are. A power cut can therefore take the last lines of a trace and leave their rows. When the trace is next opened, numbering starts after the highest number in any row's ID, so no ID is made twice.

`chat.trace_whole` is set to false when lines are gone: a file is missing, a line could not be written, or a row was made from a line that is not there. It never goes back to true.

## Reads

Up to four read-only connections answer reads. Each read of rows is one snapshot.

**Order.** Rows are in the order of a position or of a change number, never of a time. The wall clock can jump back, so a time is only for showing. The writer sets `chat.activity_change` in each write that sets `last_activity_at`, and `chats.list` goes by it. A chat that another program runs may be read long after its last change, so its place is by its time instead: it gets the number of the chat before it, and `last_activity_at` orders the chats that share a number. `artefacts.list` goes by the change number of each artefact's first version.

A page is cut at a position or at a change number, never between two rows that share one. No row is missed or sent twice.

## Indexes

| Index                                                                                                                        | Serves                                                              |
| ---------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------- |
| `<table>_by_change`                                                                                                          | `changes.since`                                                     |
| `outside_session_by_session`, `outside_session_by_chat`                                                                      | The row of a session. The first allows one                          |
| `<table>_by_position`                                                                                                        | `chat.history`, on the four thread tables                           |
| `chat_by_activity`                                                                                                           | `chats.list`                                                        |
| `segment_by_chat`, `turn_by_segment`, `summary_by_chat`                                                                      | The newest segment, turn and summary of a chat                      |
| `approval_open`, `question_open`                                                                                             | The requests that wait for an answer                                |
| `subagent_by_turn`, `usage_by_turn`                                                                                          | The parts of a turn                                                 |
| `message_by_turn`, `message_by_subagent`, `tool_call_by_turn`, `tool_call_by_subagent`, `subagent_by_chat`, `chat_by_parent` | `chat.subagents`, and the fields of a row that come from other rows |
| `queued_prompt_by_position`                                                                                                  | A chat's queue                                                      |
| `project_by_remote`, `project_by_path`                                                                                       | The project of a repo. Each allows one                              |
| `artefact_by_path`, `artefact_version_by_position`                                                                           | A file's newest version. Each allows one                            |
| `artefact_version_by_change`                                                                                                 | `artefacts.list`                                                    |
| `turn_running`, `message_open`, `tool_call_running`, `subagent_running`                                                      | The rows to mark as cut short                                       |

## Migrations

`user_version` in the database counts the migrations it has had. The helper copies the database before it applies one.

| Migration                     | Adds                                                                                     |
| ----------------------------- | ---------------------------------------------------------------------------------------- |
| `0001_meta.sql`               | `meta`                                                                                   |
| `0002_record.sql`             | The nine tables of the record                                                            |
| `0003_content.sql`            | `content`, `queued_prompt`, `message.text_bytes` and `tool_call.attachments`             |
| `0004_removed_prompts.sql`    | `queued_prompt.removed_at`                                                               |
| `0005_chat_state.sql`         | `chat.state`, `chat.queue_held` and `chat.queue_held_reason`                             |
| `0006_backup_file.sql`        | `backup_file`                                                                            |
| `0007_requests_and_queue.sql` | `chat.activity`, what an approval and a question show. Drops `queued_prompt.removed_at`  |
| `0008_session_options.sql`    | Clears `segment.options` and `segment.commands`, which have a new shape                  |
| `0009_attachments.sql`        | `content.uploaded_at`, and a name, a type and a size for each attachment                 |
| `0010_folder_trust.sql`       | `folder_trust`                                                                           |
| `0011_project.sql`            | `project`                                                                                |
| `0012_layout.sql`             | `layout`                                                                                 |
| `0013_quota.sql`              | `quota`                                                                                  |
| `0014_diffs.sql`              | Clears `tool_call.diffs`, which have a new shape                                         |
| `0015_artefact.sql`           | `artefact` and `artefact_version`                                                        |
| `0016_order.sql`              | `chat.activity_change`                                                                   |
| `0017_account.sql`            | `account`                                                                                |
| `0018_offer.sql`              | `offer`                                                                                  |
| `0019_deleted.sql`            | `deleted_chat` and `deleted_session`. Puts archived chats in `chat_by_activity`          |
| `0020_standing_question.sql`  | Lets `question.request_id` be null                                                       |
| `0021_note.sql`               | `note` and `segment.handover_text`                                                       |
| `0022_message_owner.sql`      | Indexes for the messages and calls of a turn or a subagent                               |
| `0023_outside.sql`            | `outside_session` and `segment.fork_of`. Puts the time in `chat_by_activity`             |
| `0024_settings.sql`           | `settings` and `account.is_signed_in`                                                    |
| `0025_summary.sql`            | Renames `note` to `summary`, also in `turn.kind` and in the saved layout                 |
| `0026_servers.sql`            | `segment.servers`                                                                        |
| `0027_summary_model.sql`      | `summary.model`, `summary.parts`, `summary.last_turn_id` and `chat.auto_summary_turn_id` |
| `0028_project_summary.sql`    | `project_summary`                                                                        |
| `0029_backup_folder.sql`      | `backup_folder` and `backup_file.bytes`                                                  |
| `0030_messages_only.sql`      | `segment.messages_only` and `outside_session.updated_when_failed`                        |
| `0031_introduction.sql`       | `segment.introduction`                                                                   |
| `0032_server_image.sql`       | `server_image`                                                                           |
| `0033_alerts.sql`             | Keeps the alerts on in a database that was used, because they are off by default now     |
| `0034_scripts_on.sql`         | Sets `artefact.scripts_allowed`, except where the user turned the scripts off            |
| `0035_shared_server.sql`      | `shared_server`                                                                          |
| `0036_message_into_turn.sql`  | `queued_prompt.goes_in`                                                                  |
| `0037_told_options.sql`       | `outside_session.model` and `outside_session.effort`                                     |
| `0038_answers.sql`            | `artefact.answers` and `artefact.sent_answers`                                           |
