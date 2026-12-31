---
title: Agents
tags: [ai_made, jdesk, docs]
---

# Agents

Each agent is an implementation of the `Agent` trait in `crates/jdesk-core/src/agent.rs`. The trait holds what differs between agents, and it reads no file and starts no process. Each chat gets an agent value of its own.

| Agent              | State                                                                           |
| ------------------ | ------------------------------------------------------------------------------- |
| `StandardAgent`    | Uses nothing beyond standard ACP. The tests run chats with it                   |
| `ClaudeAgent`      | Reads Claude's messages and knows its ways. The helper does not use it yet      |
| `CodexAgent`       | Reads Codex's messages and knows its ways. The helper does not use it yet       |
| `AntigravityAgent` | Reads Antigravity's messages and knows its ways. The helper does not use it yet |

## The standard agent

It covers what ACP describes:

- messages, thoughts, tool calls, plans, slash commands and session options
- approvals and question forms
- subagents with a session of their own
- context size, cost and the token counts of a turn
- the account in use, from `auth/status_update`
- the plan's meters, from `quota/status_update`

A field or a kind of update that is not known is kept in a row's `extra`.

## Differences between the three

Each of the three agents holds a standard agent and asks it for everything it does by the standard. The rest is in a folder of its own under `crates/jdesk-core/src/`: `claude/`, `codex/` and `antigravity/`.

| Item                          | Claude                                                              | Codex                                                       | Antigravity                                        |
| ----------------------------- | ------------------------------------------------------------------- | ----------------------------------------------------------- | -------------------------------------------------- |
| Command                       | `node` with the adapter `claude-agent-acp`                          | `node` with the adapter `codex-acp`                         | `agy acp`                                          |
| Declared in `initialize`      | Question forms, subagents and session cursors                       | The same                                                    | None of these                                      |
| Sign-in                       | Uses its stored sign-in, with no step to do                         | Needs `authenticate` before a session opens                 | Uses its stored sign-in, with no step to do        |
| `auth/status`                 | Tells whether it is signed in                                       | Says `unknown` until `authenticate` has been sent           | Not there                                          |
| Mode that asks first          | `default`                                                           | `read-only`                                                 | `default`                                          |
| Settings a chat can change    | `model`, `effort`, `mode`                                           | `model`, `reasoning_effort`, `mode`                         | `model`, `thought_level`, `mode`                   |
| Settings left as they are     | `agent`, `ultracode`                                                | `collaboration_mode`                                        | None                                               |
| Quota                         | `quota/status_update`                                               | `quota/status_update`                                       | The text of `/usage`                               |
| Subagents                     | A session of their own, or calls that name the parent's call        | A session of their own                                      | Calls with the subagent's ID in front of their own |
| A refused approval            | The turn goes on                                                    | The turn ends as `cancelled`                                | The turn goes on                                   |
| A background command          | Can outlive its turn. Claude then starts a turn by itself           | Can outlive its turn. Its end is one update to the old call | The turn stays open until it ends                  |
| End of a late turn            | A `usage_update` with `cumulativeUsage`                             | It starts none                                              | It starts none                                     |
| Session that is gone          | Error code -32002 from `session/resume`                             | Error code -32002 from `session/resume`                     | Any failed `session/resume`                        |
| Second program on one session | Allowed                                                             | Refused                                                     | Allowed                                            |
| Chats from outside            | Can be read without opening them                                    | Can be read without opening them                            | Come in with `session/load`, which opens them      |
| Files that can run things     | `.claude/settings.json`, `.claude/settings.local.json`, `.mcp.json` | `.codex/config.toml`                                        | None known                                         |

No agent is offered files or a terminal.

A **late turn** is work that an agent starts by itself, as when a background command has finished. Claude sends its mark at the end of a prompt's turn too, where the reply to the prompt ends the turn.

The files in the last row can hold hooks and name MCP servers. The agent runs those in a folder it has never seen, and asks nothing.

An adapter can read chats from outside when its reply to `initialize` has `_meta.sessionRead.supported`.

## Subagents with a session of their own

Claude and Codex report a subagent this way when the client declares `subagents`.

- `subagent_update` announces the subagent and tells when it is done. Its messages and tool calls come under its own session ID.
- `session_message` carries its prompt down and its answer back. Each one goes to both sessions. The copy in the subagent's session becomes a message there: the prompt from `user`, and the answer from `agent`. The copy in the parent's session is left out.
- What a subagent says of its own session, such as its model, goes in the `extra` of its row. The chat's own settings stay as they are.
- A subagent of a subagent has `parentSessionId` in its `extra`.

Codex differs in two ways. It gives a subagent no title. The answer comes as an ordinary message in the subagent's session.

An agent value remembers the subagents it has heard of. It forgets them when a new process answers `initialize`.

## Claude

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

**With a session of its own.** This is what the helper asks for. See [Subagents with a session of their own](#subagents-with-a-session-of-their-own).

**Inside the parent's session.** An adapter does this for a client that does not ask for sessions.

- The parent calls the tool `Agent`. Each call of the subagent names that call in `_meta.claudeCode.parentToolUseId`.
- The subagent's row is made at its first call, and takes its title and kind from the input of the `Agent` call. `subagent.agent_session_id` holds the ID of the `Agent` call, because there is no session.
- The row is `idle` once the `Agent` call has ended.

## Codex

### Sign-in

`session/new` fails until `authenticate` has been sent with the method `chat-gpt`. `CodexAgent` names the method and a limit of 15 seconds.

```mermaid
flowchart TD
  call["authenticate with chat-gpt"] --> works{Does the stored sign-in work?}
  works -- yes --> reply[A reply in about two seconds]
  works -- no --> wait[The adapter starts a new sign-in and waits for the user]
  wait --> late[No reply within the limit]
  late --> needed[The user has to sign in again]
```

The command sets `NO_BROWSER`, which takes the ChatGPT method off the adapter's list of sign-in methods. Version 2.18.0 of the adapter still accepts the method, and opens a browser page when the stored sign-in does not work.

### Instructions of a repo

Codex reads `AGENTS.md`. It reads `CLAUDE.md` only when a setting names it as a fallback, so the command carries that setting in `CODEX_CONFIG`. It holds for one process, and the user's own Codex settings are not changed.

### Tool calls

- **Printed text.** What a command prints comes in pieces, in `_meta.terminal_output_delta`. `CodexAgent` joins them into the call's output. Up to 4 KB, the row has each piece at once. A longer text is written when the command ends.
- **Refused calls.** A call that the user refuses gets no update of its own. When the turn ends as `cancelled`, each call that still waits for an answer or for news after one gets the status `cancelled`.

### Quota

A pool can have no meter. The pool `credits` has only a state, such as `exhausted`.

Codex has no `/usage` command over ACP. The text would go to the model as a prompt and cost tokens, so it is never sent.

## Antigravity

### Modes

A mode is offered only when it is known to ask before a write outside the chat's folder. That leaves `default`.

| Mode           | Offered | Reason                                                           |
| -------------- | ------- | ---------------------------------------------------------------- |
| `default`      | Yes     | It asks before edits and commands                                |
| `accept-edits` | No      | It also writes outside the folder with no question               |
| `auto`         | No      | It lets edits through, and it is not known to stop at the folder |
| `plan`         | No      | It is not known to ask                                           |

`settings` leaves the other modes out of the mode's list of values. The row of the segment keeps the whole list, as Antigravity sent it.

### Quota

Antigravity tells of its plan only when it gets the prompt `/usage`, which costs no tokens. `quota_from_text` reads the limits out of the reply. A limit there is what remains, and a meter holds what is used. Text with no limit that can be read gives nothing, so that the last known figures can stay.

### Subagents

A subagent's calls arrive in the chat's session. Their IDs have the form `<subagent>:<call>`, where the first part is a UUID. `subagent.agent_session_id` holds that part.

- The row is made at the subagent's first call. A subagent that makes no call has no row.
- The title and kind come from the call to `invoke_subagent`. Nothing joins that call to the subagent, so when several wait for their first call, the subagents get no title.
- The row is `idle` once the turn has ended, because nothing tells when a subagent is done.
- What a subagent says is not sent. Its answer reaches the chat only through its parent.

## Adapters

Claude and Codex speak ACP through adapters, which are npm packages. `adapters/package.json` pins both at exact versions, and `pnpm install` fetches them with the repo's other packages. pnpm takes no version that is less than a day old.

| Package                                 | Version | Engine it carries        |
| --------------------------------------- | ------- | ------------------------ |
| `@agentclientprotocol/claude-agent-acp` | 0.120.1 | Claude Agent SDK 0.3.355 |
| `@agentclientprotocol/codex-acp`        | 2.18.0  | Codex 0.180.0            |

Each adapter carries its own engine and does not use a `claude` or `codex` command that is installed on the PC. So an update of that command changes nothing in jdesk, and the engine changes only with the adapter.

Some of what the helper reads belongs to the adapters and not to ACP, so a new version can change it: `_session/read`, the `_meta` fields and `cumulativeUsage`.
