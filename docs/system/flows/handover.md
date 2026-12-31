---
title: Handover
tags: [ai_made, jdesk, docs]
---

# Handover

How a chat goes on with another agent. It stays one chat, with a segment for each agent.

## The steps

```mermaid
sequenceDiagram
  participant Client
  participant Chat as Chat task
  participant Writer as Writer thread
  participant Old as Old agent
  participant New as New agent
  Client->>Chat: chat.previewHandover
  Chat-->>Client: the text and its preview_id
  Client->>Chat: chat.handover, with the preview_id
  Chat->>Chat: make the text again and compare
  Chat->>Old: session/close, then end its scope
  Chat->>Writer: old segment ended, new segment with the text, chat's options
  Writer-->>Client: changed
  Chat-->>Client: {}
  Client->>Chat: chat.prompt
  Chat->>New: initialize, session/new, session/set_mode
  Chat->>Writer: turn, the text as a message, the prompt as a message
  Chat->>New: session/prompt, with the text and then the prompt
```

1. **The preview** changes nothing. `preview_id` is a hash of the text and the agent, so a yes stands for exactly what was shown and to whom.
2. **The handover** makes the text again. When it differs, because the chat went on meanwhile, it fails with `preview_changed`.
3. The old agent is closed before anything is written. The segments and the chat change in one write.
4. The new agent starts with the next prompt, as any chat that sleeps does. The folder is checked for it then. See [Trusted folders](../auth-and-security.md#trusted-folders).

A chat that works or waits for an answer refuses both requests with `turn_running`. A handover that fails leaves the chat as it was, and its agent running.

## The text

`handover_text` in `crates/jdesk-core/src/handover.rs` builds it:

| Part                              | Limit                   |
| --------------------------------- | ----------------------- |
| A line that says why it is there  |                         |
| The chat's newest summary, if any | 8 KB                    |
| What the user and the agent said  | 8 KB each, 32 KB in all |
| A line that marks the end         |                         |

The newest messages that fit are in it, with the oldest first. A summary's own turn, what a subagent said, thoughts and tool calls are left out. Each secret is replaced by `[secret hidden]`, which `hidden_count` counts.

`segment.handover_text` keeps the text until the first prompt of the new segment, also through a restart of the helper. It then becomes a message with the role `handover`.

The same builder makes the text for a new session of the same agent when its old one [is gone](../chat-states.md#starting-and-stopping). Nobody is asked then, because the text goes to the agent that has had it before.

## What the new agent starts with

- The model that was picked, or the agent's own. The effort is the agent's own.
- The mode in which it asks before it acts.
- The prompts that waited in the queue. They stay held when they were held.
