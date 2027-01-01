---
title: Chats from outside
tags: [ai_made, jdesk, docs]
---

# Chats from outside

How a chat that was started in a terminal, or in another program, gets into jdesk. Only the agents read their own session files. The helper checks file metadata for Claude.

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
  Helper->>Agent: _session/read, for the messages alone
  Helper-->>Client: changed, with the chat
  Client->>Helper: outside.read or outside.follow, when the user opens one
  Helper->>Agent: _session/read, or session/load
  Agent-->>Helper: its history, and a cursor
  Helper-->>Client: changed, with the chat
  Client->>Helper: outside.follow
  loop every two seconds
    Helper->>Agent: _session/read from the cursor
    Helper-->>Client: changed, with what is new
  end
  Client->>Helper: chat.prompt
  Helper->>Helper: Is the session open elsewhere?
  opt History needs a check
    Helper->>Agent: _session/read from the cursor
  end
  Helper->>Own: session/resume, then session/prompt
```

## The list

Each agent is asked for its sessions when a client opens the chat list, once an hour while a client is connected, and on `outside.refresh`. Only one agent is asked at a time. It takes none of the places of the chats that are awake, so a chat never waits for it. It starts only while 1.3 GB of memory is free, as a chat does.

These sessions are left out:

- those that jdesk started, by the session ID of a `live` segment
- those whose chat was deleted, from `deleted_session`
- those in the data folder of any copy of jdesk. The helper opened them for itself, to ask an agent what it offers or how much of its plan is used. A folder counts as one when its name has a [tier](../config.md) and it holds a jdesk database, or when the session ran in its `empty` folder
- in the daily instance, those in the scratch folder. The development instance lists only those

A session that its agent no longer lists is hidden, unless it is a chat.

## The messages of every chat

After each list the helper goes over the sessions that are not chats yet, the one that changed last first, and one at a time. It keeps only what the user and the main agent said. Tool calls, their output, thoughts, subagents and images are left out as the lines come in, so a large session takes little memory. The session is then a chat. It can be renamed and archived, and `search.find` finds its text.

- `segment.messages_only` marks such a part. The rest comes when the chat is opened. The messages show at once, and a line says after a second that the rest is being read.
- A session that changes while it has messages only is read this way again.
- A session that can't be read is left alone until it changes. `outside_session.updated_when_failed` says so.
- The reads have a process of their own for each agent, apart from the one that answers the user. No read starts while the user asks that agent for something, or while too little memory is free.
- What is left when the helper stops is read after the next list.
- `settings.read_older_chats` turns it off. `settings.get` has the progress in `older_chats`.

Antigravity's sessions are left out, because a load opens the session and can move its time. `outside.archive` archives a session that is not a chat yet, by making a chat with nothing in it. That is read when it is opened.

A chat has the session's own time in the list, whenever it is read.

## The history

When the user opens a chat, its whole history is read. The new part takes the place of the one with messages only, in one write. The chat's title, summaries and archive state stay. The messages keep their IDs, so a result of `search.find` still leads to its place. A prompt, a handover or a copy in a chat that has messages only waits for the same read.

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

A later read starts at `segment.read_cursor` and adds to the last turn. When the agent refuses that place, the whole history is read again as a new copy, as after a load. After a load, a session is loaded again when it is opened or gets a prompt, if the agent's time for it has changed. That time is asked for before and after the load. When it has moved to a time after the load began, another program has added something, and the session is loaded again, three times at most. Antigravity also moves the time by itself at the first load, to just after the last turn. That does not count. The new copy is a segment of its own and the chat's generation goes up. The old copy is hidden, unless it holds more than the new one. Once jdesk has run a turn in the session there are no more new copies. See [Turns of both programs](#turns-of-both-programs).

## A prompt

A prompt goes into the session that the other program started. That program has the turn when it opens the session again.

**Two programs never have the session open at once.** Claude and Antigravity have no lock. A program that has a session open goes on from what it knew when it opened it. The turns that another program has added since are then no longer in the session. So the helper looks before every prompt:

```mermaid
flowchart TD
  prompt[A prompt is next] --> open{Is the session open in another program?}
  open -- "yes, or nothing can tell" --> stays["The prompt is not sent: open_elsewhere"]
  open -- no --> changed{Does the history need a read?}
  changed -- no --> send
  changed -- yes --> read[Bring in what is new]
  read --> behind{Has the session changed since the chat's agent opened it?}
  behind -- yes --> restart[Start the agent again] --> prompt
  behind -- no --> send[Send the prompt]
```

| Agent       | How the helper tells that the session is open elsewhere                                                                                                                                                                 |
| ----------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Claude      | `claude agents --json` lists the open sessions, with the ID of the process of each. It needs the [installed](../agents.md#the-users-own-programs) `claude`                                                              |
| Codex       | Codex refuses to resume a session that another program has open. The agent beside the chats resumes it for a moment. Once the chat's own agent has the session, it keeps the others out                                 |
| Antigravity | Nothing lists the open sessions. A process of `agy` counts when its working folder is that of the session or can't be read, when its arguments name the session, and when it is a server that can have any session open |

`Agent::open_check` in `crates/jdesk-core/src/agent.rs` says which way is used, and `outside/open_check.rs` in the helper does it. The helper knows its own processes by their scope. A look that fails or takes more than 5 seconds counts as open.

- Typing in a shared chat leaves the session alone. Send checks it before starting the agent.
- A prompt that the user sends is looked at before it is saved. When the session is open elsewhere, `chat.prompt` fails with `open_elsewhere` and the sending tab puts the draft back.
- When the agent has to start for it, there is a second look once the agent is ready.
- A prompt that waits in the queue is looked at when its turn comes. The queue is then held as `open_elsewhere`.
- A message for the turn that runs is looked at before it is handed over. It waits in the queue when the session is open elsewhere.
- The answer to a question that stands goes the same way. A summary asks for no look, because it is written from the record.

**Claude's file check.** The helper keeps a mark of the transcript and its sidecars in memory. It records their identity, size, modification time and change time, with nanoseconds. A settled read of the history must see the same mark before and after it runs. The helper can then skip the next read if the mark still matches. A missing file, a time that moves backwards or any other difference sends the check back to the reader.

After a turn changes the mark, the helper starts a read in the background. The agent can still write after the turn ends, so the file time at turn end alone cannot confirm the history. Send checks the mark again before using that read. A new change or an unfinished read can still cost as much as a full history check.

**Closing the other program.** Claude Desktop keeps the process of a chat for hours after the user has left the chat, and Claude lists it as `idle`. `outside.holder` names such a process, and `outside.close` ends it with SIGTERM, waits up to 10 seconds until it is gone, and looks at the session again. The session keeps all of its turns. `outside/holder.rs` has the checks:

- The session is open in one process only, and `claude agents --json` says at that moment that it is idle.
- It is a process of the same user, and its program is Claude's.
- It has no controlling terminal. Closing one that has would close the window that the user works in.
- It has no shell for a child. Claude runs each command in one, and says `idle` while a command runs in the background. While a subagent works, it says `busy`.
- It is the process that was named. The name has its number, the time that Claude lists and the kernel's own count of when it started, so another process with the same number is never closed.

A process that stays gets no other signal, and `outside.close` fails with `not_closed`. Codex and Antigravity don't tell which process has a session or whether it is idle, so nothing is named for them.

**What is left.** A program that opens the session between the look and the prompt is not seen. For Claude that is the time of one short read. An `agy` that was started in another folder, and has the session open without naming it in its arguments, is not seen either. A change that adds no message, such as when another program shortens the history, does not start the agent again.

The first prompt adds a `live` segment with the ID of the session. The session keeps its model unless the user picks another. See [The model](#the-model). The chat's mode is the one that asks first until the user picks another.

## The model

A chat goes on with what the last reply of its session ran on. The helper asks for it with `session/options`, which opens no session and runs no hook and no MCP server. It does so when the user opens the chat, and before the first prompt after another program's turn.

| Agent       | Model | Effort level                                    |
| ----------- | ----- | ----------------------------------------------- |
| Claude      | Yes   | No. It gives the level of the user's settings   |
| Codex       | Yes   | Yes                                             |
| Antigravity | No    | No. After a load it gives its own default model |

- `outside_session.model` and `outside_session.effort` keep what was told last. The chat takes a new value over only while its own is the same as that. So what the user picked stays.
- A model that the agent no longer offers is left out. The chat shows the agent's default and goes on with it.

## Turns of both programs

A session holds the turns of jdesk and those of other programs. jdesk's own were recorded as they ran, with times and usage that a history lacks, so they are not read again. `leave_out_known` in `crates/jdesk-core/src/known.rs` takes them out of what a read gives:

- An agent gives a message and a tool call the same ID in a history as it did in the turn. A prompt with everything up to the next one is jdesk's own when one of its IDs is that of a recorded row.
- Antigravity's IDs only count the steps of a session. There the text has to be the same too.
- A turn that was cancelled may have no ID in the history. It goes by what was typed in its prompt.
- Claude writes `[Request interrupted by user]` after a cancelled turn, and `No response requested.` once the session is opened again. After a turn of jdesk's these are left out. `marks_cancel` and `fills_gap` of the agent trait know them.
- A history that ends with the prompt jdesk sent last, and no answer, is left for a later read. The agent may still be writing the turn down.

`segment.read_cursor` of a `live` segment is the place up to which the session is known. A read with no history updates needs no comparison with the saved thread. A comparison for Claude or Codex uses their stable IDs and reads text only where a prompt needs it. What is new goes in a `read` segment after it, and the next prompt starts another `live` one. The thread shows no line between them.

A turn that jdesk recorded stays in the chat, also when the session no longer has it.

## The copy

`outside.fork` reads what is new, then adds a `live` segment that names the session in `fork_of`. No agent starts yet. The chat's own agent sends `session/fork` when the first prompt goes out. It needs no look, because nothing is added to the session itself. When the session is gone by then, the chat goes on in a new one with what was said last, as after [any lost session](one-turn.md).

The chat leaves its old session behind from then on, and `chat.is_shared` is false.
