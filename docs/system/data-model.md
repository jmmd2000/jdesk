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

Times are UTC milliseconds. A yes or no is stored as 1 or 0. Lists and objects are stored as JSON text.

## Tables

| Table       | One row for each                                                                   |
| ----------- | ---------------------------------------------------------------------------------- |
| `chat`      | Chat                                                                               |
| `segment`   | Stretch of a chat in one agent session                                             |
| `turn`      | Prompt and the work that follows it, or work the agent started by itself           |
| `message`   | Message from the user or the agent, thought, or handover text                      |
| `tool_call` | Tool call                                                                          |
| `subagent`  | Subagent a turn started                                                            |
| `approval`  | Permission the agent asked for                                                     |
| `question`  | Question the agent asked. It has the columns of `approval`                         |
| `usage`     | Turn's context size, tokens and cost                                               |
| `meta`      | Value the helper keeps about itself: the change number, and when it last did a job |

`crates/jdesk-core/src/record.rs` describes every column. `crates/jdesk-store/src/migrations/` has the SQL.

Fixed sets of values, such as a turn's `status`, are checked when a row is written. The `kind` and `status` of a tool call and the `state` of a subagent are kept as the agent sent them.

`chat.project_id` has no foreign key, because there is no table of projects yet.

## Writes

Only the writer thread writes. A write is a list of up to 200 patches. A patch names a table, a row's ID and the fields to set. A row that does not exist is created. The patches apply in order, all or none.

Each write raises the change number by one and stamps every row it touches. The rows are read back and checked against their Rust types before the write is kept.

A patch that changes a chat's `generation` also sends `gone` to every client.

## Reads

Up to four read-only connections answer reads. Each read of rows is one snapshot.

A page is cut at a position or at a change number, never between two rows that share one. No row is missed or sent twice.

## Indexes

| Index                                | Serves                                    |
| ------------------------------------ | ----------------------------------------- |
| `<table>_by_change`                  | `changes.since`                           |
| `<table>_by_position`                | `chat.history`, on the four thread tables |
| `chat_by_activity`                   | `chats.list`. Archived chats are left out |
| `segment_by_chat`, `turn_by_segment` | The newest segment and turn of a chat     |
| `approval_open`, `question_open`     | The requests that wait for an answer      |
| `subagent_by_turn`, `usage_by_turn`  | The parts of a turn                       |

## Migrations

`user_version` in the database counts the migrations it has had. The helper copies the database before it applies one.

| Migration         | Adds                          |
| ----------------- | ----------------------------- |
| `0001_meta.sql`   | `meta`                        |
| `0002_record.sql` | The nine tables of the record |
