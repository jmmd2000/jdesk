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
  content }o..o{ message : "named by"
  content }o..o{ tool_call : "named by"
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

`content`, `backup_file` and `meta` have none of these. They are the helper's own bookkeeping.

Times are UTC milliseconds. A yes or no is stored as 1 or 0. Lists and objects are stored as JSON text.

## Row IDs

| Row                              | ID                                                       |
| -------------------------------- | -------------------------------------------------------- |
| Made from a line the agent sent  | The segment's ID, the line's number and the table's name |
| Turn that a prompt opened        | The queued prompt's ID                                   |
| Message that holds a sent prompt | The queued prompt's ID, then `-message`                  |

The same lines always give the same IDs. A line's number is its number in the segment's trace.

## Tables

| Table           | One row for each                                                                                                                                     |
| --------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------- |
| `chat`          | Chat                                                                                                                                                 |
| `segment`       | Stretch of a chat in one agent session                                                                                                               |
| `turn`          | Prompt and the work that follows it, or work the agent started by itself                                                                             |
| `message`       | Message from the user or the agent, thought, or handover text                                                                                        |
| `tool_call`     | Tool call                                                                                                                                            |
| `subagent`      | Subagent a turn started                                                                                                                              |
| `approval`      | Permission the agent asked for                                                                                                                       |
| `question`      | Question the agent asked. It has the columns of `approval`                                                                                           |
| `usage`         | Turn's context size, tokens and cost                                                                                                                 |
| `queued_prompt` | Prompt that waits to be sent. The row goes when it is sent. When the user takes it out of the queue, the row stays with `removed_at` set and no text |
| `content`       | Content file, with its size and when it was first seen                                                                                               |
| `backup_file`   | Content file in a backup folder, with the date of the newest daily copy that names it                                                                |
| `meta`          | Value the helper keeps about itself: the change number, and when it last did a job                                                                   |

`crates/jdesk-core/src/record.rs` describes every column. `crates/jdesk-store/src/migrations/` has the SQL.

Fixed sets of values, such as a turn's `status`, are checked when a row is written. The `kind` and `status` of a tool call and the `state` of a subagent are kept as the agent sent them. The helper adds two values of its own: `cut_short`, for a call or a subagent whose agent stopped first, and `cancelled`, for a call that still ran when its turn was cancelled.

`usage.tokens` holds the counts of the whole turn under `total`. `usage.cost` is what the session has cost up to that turn, as the agent gives it.

A text inside `extra` is cut after 4 KB, and its full length follows. The trace has the whole of it.

`chat.state`, `chat.queue_held` and `chat.queue_held_reason` are explained in [Chat states](chat-states.md).

`chat.project_id` has no foreign key, because there is no table of projects yet.

## Writes

Only the writer thread writes. A write is a list of up to 200 patches. A patch names a table, a row's ID and the fields to set. A row that does not exist is created. The patches apply in order, all or none. `extra` is merged into what the row holds, objects inside objects too. Every other field is replaced.

Each write raises the change number by one and stamps every row it touches. The rows are read back and checked against their Rust types before the write is kept. A row that names a content file the store does not have is refused.

A patch that changes a chat's `generation` also sends `gone` to every client.

`RecordWriter` stands in front of this for a chat's own writes. It moves large content into files, holds the text of each message still being written, and marks what is left running as cut short.

## Content files

A large field is a file named by its SHA-256 hash, at `content/ab/cd/<hash>`. The row keeps the hash. Rows with the same content share one file.

| Field                        | In the row                                       | In a file              |
| ---------------------------- | ------------------------------------------------ | ---------------------- |
| Tool call's input and output | Up to 4 KB. A longer one leaves its first 4 KB   | The whole, over 4 KB   |
| Message text                 | Up to 256 KB. A longer one leaves its first 4 KB | The whole, over 256 KB |
| Text of a file in a diff     | Never                                            | Always                 |
| Image                        | Never                                            | Always                 |

`message.text_bytes` is set when the row holds only the start of the text.

A message still being written stays in its row up to 256 KB. Past that, the whole text goes to a file in `spool/`, and each new piece is added to it. When the message is complete, the file is hashed and moved to `content/`. A spool file that a crash left is moved there at the next start.

An image that is not valid base64 is left out. The trace has what the agent sent.

**Order.** A file is written under another name, saved to disk and renamed. Its `content` row follows, then the row that names it. So a crash can leave a file that no row names, and never a row that names a missing file.

**Sweep.** One sweep deletes. It removes a file that no row names and that was last saved over an hour ago. A save of content that already has a file sets the file's time to now. A lock keeps a save and a sweep apart. The helper runs the sweep once an hour.

## Traces

The raw lines of a segment are kept in `trace/<chat>/`. Only the owner can read them.

| File                  | Holds                                                         |
| --------------------- | ------------------------------------------------------------- |
| `<segment>.jsonl`     | Lines since the chat last woke. New lines go at the end       |
| `<segment>.jsonl.zst` | The lines before that, compressed when the chat went to sleep |

Each line is a JSON object:

| Field       | Meaning                                                                                                   |
| ----------- | --------------------------------------------------------------------------------------------------------- |
| `number`    | The line's number in its segment                                                                          |
| `at`        | The wall clock, in UTC milliseconds                                                                       |
| `since`     | The steady clock, in milliseconds                                                                         |
| `direction` | `to_agent`, `from_agent`, `stderr` for the agent's error output, or `helper` for an event of the helper's |
| `adapter`   | The agent's adapter and its version                                                                       |
| `line`      | The line itself                                                                                           |

A last line that a crash cut off is left out by the reader, and removed when the trace is next opened. A line that a crash left in both files is read once.

Lines are not saved to disk one by one, and the rows made from them are. A power cut can therefore take the last lines of a trace and leave their rows. When the trace is next opened, numbering starts after the highest number in any row's ID, so no ID is made twice.

`chat.trace_whole` is set to false when lines are gone: a file is missing, a line could not be written, or a row was made from a line that is not there. It never goes back to true.

## Reads

Up to four read-only connections answer reads. Each read of rows is one snapshot.

A page is cut at a position or at a change number, never between two rows that share one. No row is missed or sent twice.

## Indexes

| Index                                                                   | Serves                                    |
| ----------------------------------------------------------------------- | ----------------------------------------- |
| `<table>_by_change`                                                     | `changes.since`                           |
| `<table>_by_position`                                                   | `chat.history`, on the four thread tables |
| `chat_by_activity`                                                      | `chats.list`. Archived chats are left out |
| `segment_by_chat`, `turn_by_segment`                                    | The newest segment and turn of a chat     |
| `approval_open`, `question_open`                                        | The requests that wait for an answer      |
| `subagent_by_turn`, `usage_by_turn`                                     | The parts of a turn                       |
| `queued_prompt_by_position`                                             | A chat's queue                            |
| `turn_running`, `message_open`, `tool_call_running`, `subagent_running` | The rows to mark as cut short             |

## Migrations

`user_version` in the database counts the migrations it has had. The helper copies the database before it applies one.

| Migration                  | Adds                                                                         |
| -------------------------- | ---------------------------------------------------------------------------- |
| `0001_meta.sql`            | `meta`                                                                       |
| `0002_record.sql`          | The nine tables of the record                                                |
| `0003_content.sql`         | `content`, `queued_prompt`, `message.text_bytes` and `tool_call.attachments` |
| `0004_removed_prompts.sql` | `queued_prompt.removed_at`                                                   |
| `0005_chat_state.sql`      | `chat.state`, `chat.queue_held` and `chat.queue_held_reason`                 |
| `0006_backup_file.sql`     | `backup_file`                                                                |
