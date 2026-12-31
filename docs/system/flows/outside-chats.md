---
title: Chats from outside
tags: [ai_made, jdesk, docs]
---

# Chats from outside

How a chat that was started in a terminal, or in another program, gets into jdesk. Only the agents are asked for it. The helper opens no file of theirs.

## The steps

```mermaid
sequenceDiagram
  participant Client
  participant Helper
  participant Agent as Agent beside the chats
  participant Own as The chat's own agent
  Client->>Helper: chats.list, or outside.refresh
  Helper->>Agent: session/list, page by page
  Helper-->>Client: changed, with an outside_session row for each session
  Client->>Helper: outside.read, when the user opens one
  Helper->>Agent: _session/read, or session/load
  Agent-->>Helper: its history, and a cursor
  Helper-->>Client: changed, with the chat
  Client->>Helper: outside.follow
  loop every two seconds
    Helper->>Agent: _session/read from the cursor
    Helper-->>Client: changed, with what is new
  end
  Client->>Helper: outside.fork
  Client->>Helper: chat.prompt
  Helper->>Own: session/fork, then session/prompt
```

## The list

Each agent is asked for its sessions when a client opens the chat list, once an hour while a client is connected, and on `outside.refresh`. Only one agent is asked at a time. It takes none of the places of the chats that are awake, so a chat never waits for it. It starts only while 1.3 GB of memory is free, as a chat does.

These sessions are left out:

- those that jdesk runs, by the session ID of a `live` segment
- those whose chat was deleted, from `deleted_session`
- those in the data folder of any copy of jdesk. The helper opened them for itself, to ask an agent what it offers or how much of its plan is used. A folder counts as one when its name has a [tier](../config.md) and it holds a jdesk database, or when the session ran in its `empty` folder
- in the daily instance, those in the scratch folder. The development instance lists only those

A session that its agent no longer lists is hidden, unless it is a chat.

## The history

A session is only a row of the list until the user opens it. Its history is read then, and it becomes a chat. `search.find` finds the text of a session from that moment.

| Agent                   | Request         | Opens the session | Followed |
| ----------------------- | --------------- | ----------------- | -------- |
| Claude and Codex        | `_session/read` | No                | Yes      |
| Antigravity, or another | `session/load`  | Yes               | No       |

An agent that can read says so with `_meta.sessionRead.supported` in its reply to `initialize`. A read runs nothing in the session's folder, so it needs no [trust](../auth-and-security.md#trusted-folders). A load does.

The history comes as `session/update` lines, and `HistoryReader` in `crates/jdesk-core/src/outside.rs` turns them into rows. They are not traced.

- A turn starts with each prompt. A history says nothing of times, so every turn of it has the time when the session last changed.
- A history that does not start with a prompt sets `read_short`.
- The rows are made in a scratch database and put in the record in one write. A read that fails leaves nothing.
- The chat's place in the list is by its time. See [Reads](../data-model.md#reads).

A later read starts at `segment.read_cursor` and adds to the last turn. When the agent refuses that place, the whole history is read again as a new copy, as after a load. A chat on screen does that once each time it is opened. After a load, a session that has changed is loaded again when the user asks. The new copy is a segment of its own and the chat's generation goes up. The old copy is hidden, unless it holds more than the new one.

## The copy

`outside.fork` reads what is new, then adds a `live` segment that names the session in `fork_of`. No agent starts yet. The chat's own agent sends `session/fork` when the first prompt goes out, so two programs never write one session. When the session is gone by then, the chat goes on in a new one with what was said last, as after [any lost session](one-turn.md).

The chat leaves its old session behind from then on.
