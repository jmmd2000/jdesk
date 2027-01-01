---
title: One turn
tags: [ai_made, jdesk, docs]
---

# One turn

How a prompt goes from a client to an agent, and how the reply comes back. [Chat states](../chat-states.md) has the rules that decide each step.

## A new chat with one approval

```mermaid
sequenceDiagram
  participant Client
  participant API as api
  participant Chat as Chat task
  participant ACP as acp
  participant Agent as Agent, in its scope
  participant Writer as Writer thread
  Client->>API: chat.start
  API->>API: check the attachments, the agent and what the folder would run, take a place
  API->>Writer: project, when the repo is new
  API->>Writer: chat and segment
  Writer-->>Client: changed
  API->>Chat: the prompt
  Chat->>ACP: start the agent
  Chat->>Writer: queued prompt
  Writer-->>Client: changed
  API-->>Client: the chat's ID
  ACP->>Agent: initialize, session/new, session/set_mode
  Agent-->>ACP: replies
  ACP->>Chat: agent ready
  Chat->>Writer: turn, and the prompt as its first message
  Writer-->>Client: changed
  Chat->>ACP: session/prompt
  ACP->>Agent: session/prompt
  Agent-->>ACP: agent_message_chunk
  ACP->>Chat: update
  Chat->>Writer: message row, then its text
  Writer-->>Client: changed, then stream
  Agent-->>ACP: session/request_permission
  ACP->>Chat: request received
  Chat->>Writer: approval
  Writer-->>Client: changed
  Client->>API: approval.answer
  API->>Chat: the answer
  Chat->>ACP: the answer
  ACP->>Agent: reply to session/request_permission
  Agent-->>ACP: reply to session/prompt
  ACP->>Chat: turn ended
  Chat->>Writer: turn ended
  Writer-->>Client: changed
```

`acp` puts every line in the trace before anything reads it, in both directions. The diagram leaves that out.

The chat task takes one event at a time and carries out its effects in order. The writer confirms a write before the next effect. So a prompt is saved before it is sent, and a client has a message's row before its first `stream`.

## A prompt in an open chat

The sending tab takes the message out of its draft and shows it at the end of the chat before `chat.prompt` answers. For a chat that is ready to start a turn, the line below it says which agent is starting. Another tab sees the prompt once the helper has accepted it. The saved queue or the message in the turn then takes the place of the preview, by prompt ID.

A refusal puts the text and files back with what the user added meanwhile. The tab keeps the same prompt ID when the outcome is uncertain, including when the page reloads during a send. If the prompt arrives in the chat after reconnecting, the restored part leaves the draft. A retry of an unchanged prompt with an unknown outcome sends only that prompt and leaves newer text in the box.

The helper saves a prompt once it has passed the checks needed to accept it. If the agent fails to start after acceptance, the queue keeps the prompt and the chat gives the reason.

## The text of a reply

The writer holds the whole text of a message that is still being written. It sends each new piece to every client at once as `stream`, and saves the row about four times a second. The row is saved a last time when the message ends.

A client that connects in the middle of a reply reads the text saved so far. The next `stream` may then start after the end of that text. The client leaves it out, and the next `changed` brings the row with everything up to that point.

## A chat that wakes

Typing in a chat that already has an agent marks it as in use without waiting for a history check. Send shows the message straight away. The status changes to “Starting” when the helper starts an agent for it.

| The segment has                      | What `acp` sends | Where the chat goes on                                |
| ------------------------------------ | ---------------- | ----------------------------------------------------- |
| No session                           | `session/new`    | The same segment                                      |
| A session                            | `session/resume` | The same segment                                      |
| A session that the agent has no more | `session/new`    | A new segment, with `handover_pending` set on its row |

`handover_pending` says that the agent knows nothing of the chat so far. The first prompt goes out after a text with what was said last. See [Chat states](../chat-states.md#starting-and-stopping).

The mode, the model and the effort are set after each of these, and the chat's row then has what the session uses. A start that fails at any step ends the agent, holds the prompt and leaves the reason in `chat.last_error`.
