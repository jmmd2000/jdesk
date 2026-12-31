---
title: Agents
tags: [ai_made, jdesk, docs]
---

# Agents

Each agent is an implementation of the `Agent` trait in `crates/jdesk-core/src/agent.rs`. The trait holds what differs between agents, and it reads no file and starts no process. Each chat gets an agent value of its own.

| Agent           | State                                                                      |
| --------------- | -------------------------------------------------------------------------- |
| `StandardAgent` | Uses nothing beyond standard ACP. The tests run chats with it              |
| `ClaudeAgent`   | Reads Claude's messages and knows its ways. The helper does not use it yet |
| Codex           | Its adapter is pinned. It has no agent in the code                         |
| Antigravity     | Not built                                                                  |

## The standard agent

It covers what ACP describes:

- messages, thoughts, tool calls, plans, slash commands and session options
- approvals and question forms
- subagents with a session of their own
- context size, cost and the token counts of a turn
- the account in use, from `auth/status_update`
- the plan's meters, from `quota/status_update`

A field or a kind of update that is not known is kept in a row's `extra`.

## What Claude adds

`ClaudeAgent` holds a standard agent and asks it for everything that Claude does by the standard. The rest is in `crates/jdesk-core/src/claude/`.

| Item                       | Claude                                                                                                         |
| -------------------------- | -------------------------------------------------------------------------------------------------------------- |
| Command                    | `node`, with the adapter's `dist/index.js` from the adapters folder                                            |
| Declared in `initialize`   | Question forms, subagents and session cursors. No files and no terminal                                        |
| Sign-in                    | Claude uses its own stored sign-in. The helper has no step to do                                               |
| Mode that asks first       | `default`                                                                                                      |
| Settings a chat can change | The options `model`, `effort` and `mode`. The others, such as `agent` and `ultracode`, stay as Claude has them |
| End of a late turn         | A `usage_update` with `cumulativeUsage`                                                                        |
| Session that is gone       | Error code -32002 from `session/resume`                                                                        |
| Chats from outside         | Can be read when the reply to `initialize` has `_meta.sessionRead.supported`                                   |
| Files that can run things  | `.claude/settings.json`, `.claude/settings.local.json` and `.mcp.json`                                         |

A **late turn** is work that Claude starts by itself, as when a background command has finished. Claude sends the same mark at the end of a prompt's turn, where the reply to the prompt ends the turn.

The files in the last row can hold hooks and name MCP servers. Claude runs those in a folder it has never seen, and asks nothing.

### Usage and quota

Claude sends the limits of the plan twice: in the standard `quota/status_update`, and in a `_meta` field of its own on `usage_update`. The standard message is read. The other is kept in the usage row's `extra`.

The plan is a list of pools, and each pool has meters. The pool `plan` has a 5-hour meter and a weekly one, each with the percentage used and the time it starts again. A model can have a weekly pool of its own. Each message holds every pool, and replaces the one before.

### Subagents

Claude reports a subagent in one of two ways. Both fill the same rows.

```mermaid
flowchart TD
  line[Line about a subagent] --> own{Does it have its own session?}
  own -- yes --> session[Rows go by its session ID]
  own -- no --> launch["Rows go by the ID of the Agent call"]
  session --> rows["subagent, and its messages, tool calls and approvals"]
  launch --> rows
```

**With a session of its own.** This is what the helper asks for.

- `subagent_update` announces the subagent and tells when it is done. Its messages and tool calls come under its own session ID.
- `session_message` carries its prompt down and its answer back. Claude sends each one to both sessions. The copy in the subagent's session becomes a message there: the prompt from `user`, and the answer from `agent`. The copy in the parent's session is left out.
- What a subagent says of its own session, such as its model, goes in the `extra` of its row. The chat's own settings stay as they are.
- A subagent of a subagent has `parentSessionId` in its `extra`.

**Inside the parent's session.** An adapter does this for a client that does not ask for sessions.

- The parent calls the tool `Agent`. Each call of the subagent names that call in `_meta.claudeCode.parentToolUseId`.
- The subagent's row is made at its first call, and takes its title and kind from the input of the `Agent` call. `subagent.agent_session_id` holds the ID of the `Agent` call, because there is no session.
- The row is `idle` once the `Agent` call has ended.

To tell the two apart, `ClaudeAgent` remembers the subagents it has heard of. It forgets them when a new process answers `initialize`.

## Adapters

Claude and Codex speak ACP through adapters, which are npm packages. `adapters/package.json` pins both at exact versions, and `pnpm install` fetches them with the repo's other packages. pnpm takes no version that is less than a day old.

| Package                                 | Version | Engine it carries        |
| --------------------------------------- | ------- | ------------------------ |
| `@agentclientprotocol/claude-agent-acp` | 0.120.1 | Claude Agent SDK 0.3.355 |
| `@agentclientprotocol/codex-acp`        | 2.18.0  | Codex 0.180.0            |

Each adapter carries its own engine and does not use a `claude` or `codex` command that is installed on the PC. So an update of that command changes nothing in jdesk, and the engine changes only with the adapter.

Some of what the helper reads belongs to the adapters and not to ACP, so a new version can change it: `_session/read`, the `_meta` fields and `cumulativeUsage`.
