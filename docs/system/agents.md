---
title: Agents
tags: [ai_made, jdesk, docs]
---

# Agents

Each agent is an implementation of the `Agent` trait in `crates/jdesk-core/src/agent.rs`. The trait holds what differs between agents, and it reads no file and starts no process. Each process of a chat gets an agent value of its own, because the value remembers what it hears.

`crates/jdesk/src/chats/agents.rs` picks the agent by the chat's `agent`. An agent that can't be started is marked as not available in `agents.list`, with the [reason](#the-users-own-programs). The others and every stored chat still work.

| Agent              | Reads                                                                             |
| ------------------ | --------------------------------------------------------------------------------- |
| `StandardAgent`    | Nothing beyond standard ACP. The other three are built on it                      |
| `ClaudeAgent`      | Claude's messages and ways                                                        |
| `CodexAgent`       | Codex's messages and ways. It has not been run against the real Codex             |
| `AntigravityAgent` | Antigravity's messages and ways. It has not been run against the real Antigravity |

## The standard agent

It covers what ACP describes:

- messages, thoughts, tool calls, plans, slash commands and session options
- approvals and question forms
- subagents with a session of their own
- context size, cost and the token counts of a turn
- the name of the account's plan, from `auth/status` or `auth/status_update`
- the plan's meters, from `quota/status_update`

A field or a kind of update that is not known is kept in a row's `extra`.

## Differences between the three

Each of the three agents holds a standard agent and asks it for everything it does by the standard. The rest is in a folder of its own under `crates/jdesk-core/src/`: `claude/`, `codex/` and `antigravity/`.

| Item                          | Claude                                                              | Codex                                                       | Antigravity                                                   |
| ----------------------------- | ------------------------------------------------------------------- | ----------------------------------------------------------- | ------------------------------------------------------------- |
| Command                       | `node` with the adapter `claude-agent-acp`                          | `node` with the adapter `codex-acp`                         | `agy acp`                                                     |
| Declared in `initialize`      | Question forms, subagents and session cursors                       | The same                                                    | None of these                                                 |
| Sign-in                       | Uses its stored sign-in, with no step to do                         | Uses its stored sign-in. `authenticate` only tries it       | Uses its stored sign-in, with no step to do                   |
| `auth/status`                 | Tells whether it is signed in                                       | Says `unknown` when it needs over 0.1 s, as at a start      | Not there                                                     |
| Mode that asks first          | `default`                                                           | `read-only`                                                 | `default`                                                     |
| Settings a chat can change    | `model`, `effort`, `mode`                                           | `model`, `reasoning_effort`, `mode`                         | `model`, `thought_level`, `mode`                              |
| Settings left as they are     | `agent`, `ultracode`                                                | `collaboration_mode`                                        | None                                                          |
| User's own skills             | Marked in the description                                           | By name                                                     | By name                                                       |
| Quota                         | `quota/status_update`                                               | `quota/status_update`                                       | The text of `/usage`                                          |
| Subagents                     | A session of their own, or calls that name the parent's call        | A session of their own                                      | Calls with the subagent's ID in front of their own            |
| A question                    | A form                                                              | A form                                                      | A tool call. The answer is the next prompt                    |
| A refused approval            | The turn goes on                                                    | The turn ends as `cancelled`                                | The turn goes on                                              |
| A background command          | Can outlive its turn. Claude then starts a turn by itself           | Can outlive its turn. Its end is one update to the old call | The turn stays open until it ends                             |
| End of a late turn            | A `usage_update` with `cumulativeUsage`                             | It starts none                                              | It starts none                                                |
| A message into a turn         | `_session/steering`                                                 | `_session/steering`                                         | None. It waits for the end of the turn                        |
| Session that is gone          | Error code -32002 from `session/resume`                             | Error code -32002 from `session/resume`                     | Any failed `session/resume`                                   |
| Second program on one session | Allowed                                                             | Refused                                                     | Allowed                                                       |
| Open in another program       | `claude agents --json`                                              | The refusal                                                 | The processes of `agy`                                        |
| Its own MCP servers           | `~/.claude.json`, `.mcp.json`                                       | `~/.codex/config.toml`, `.codex/config.toml`                | `~/.gemini/config/mcp_config.json`, `.agents/mcp_config.json` |
| Files that can run things     | `.claude/settings.json`, `.claude/settings.local.json`, `.mcp.json` | `.codex/config.toml`                                        | None known                                                    |

No agent is offered files or a terminal. Each gets the [MCP servers](mcp-servers.md) of jdesk's list, and those switched on for every agent, that its own config lacks.

A **late turn** is work that an agent starts by itself, as when a background command has finished. Claude sends its mark at the end of a prompt's turn too, where the reply to the prompt ends the turn.

The files in the last row can hold hooks and name MCP servers. The agent runs those in a folder it has never seen, and asks nothing.

## A message into a turn

Both adapters have the same extension for it, which is no part of ACP. `crates/jdesk-core/src/steering.rs` has its words, and `ClaudeAgent` and `CodexAgent` use it.

- The reply to `initialize` has `_meta.steering.supported`.
- `_session/steering` takes a session and the content of a prompt. The helper asks with `idleBehavior` set to `promptRequired`. The adapter then starts no turn when the one that ran has just ended.
- The outcome `injected` means that the agent has the message. `promptRequired`, `failed` and an error mean that it does not.
- The request names the prompt in `_meta.jdesk`, so that the answer can be told apart in a trace too.

Codex takes the message at its next step, also with an approval open. Claude does the same, but the adapter gives it a message that comes while a request waits only after the present work. `keeps_messages_for_requests` says so.

[Chat states](chat-states.md#a-message-for-the-turn-that-runs) has the rules.

## Sign-in

The helper uses the sign-in that the agent has stored, and never starts a new one. It asks `auth/status` after `initialize`. An agent that works beside the chats then gets the agent's sign-in call, if it has one. A chat goes without that call, because it can take seconds.

When the user has to sign in again, `chat.last_error` or the error of the turn says so and names the command: `claude auth login`, `codex login` or `agy`. That covers an answer of `unauthenticated`, a sign-in call that fails or gets no reply in time, and the error code -32000 from any request.

The `account` table keeps the name of the plan and whether the sign-in worked when it was last used, and `agents.list` gives both. A session that opens shows that it works, and an error that asks for a sign-in shows that it does not. The helper gets the plan from ACP in chat sessions and in sessions it opens beside the chats. It keeps only the plan label from the active account and tells clients when the plan changes.

An agent that has yet to offer its options, or whose offer is six hours old, is checked in the background when a client asks for the agent list. The check starts a process with no prompt and needs a free place. **Check again** in Settings asks a signed-in agent for its current plan and options straight away. A session that offers the same options leaves the saved offer alone. A completed check records its time so a helper restart keeps the six-hour interval.

Every 20 seconds the helper checks each sign-in file's modification time. A change asks the agent for its models and plan as soon as there is a free place. Codex writes its file again each time it starts, so a file that was checked is left alone for 30 minutes. A file that is new is checked at once, and so is a change between signed in and signed out. A check that fails is tried again after 5 minutes. The helper opens no credential file. When there is no file, as with Antigravity's keyring, it runs the CLI's sign-in status command and uses its exit code. This detects a change between signed in and signed out. Use **Check again** after a keyring account switch if both accounts report signed in.

A session with no models leaves a saved offer with models in place. A start that would reject a model from a saved offer asks for a fresh list first. If the check can't get one, the new session decides.

## Modes

A chat keeps its mode by the agent's own ID. The interface gives the modes of every agent the same names and the same order, in `modes.ts`:

| Shared name  | Claude Code         | Codex                                       | Antigravity    |
| ------------ | ------------------- | ------------------------------------------- | -------------- |
| Ask first    | `default`           | `read-only`                                 | `default`      |
| Accept edits | `acceptEdits`       | `workspace-write`                           | `accept-edits` |
| Auto         | `auto`              | `agent`                                     | `auto`         |
| Full access  | `bypassPermissions` | `agent-full-access`                         | None           |
| Plan         | `plan`              | `plan`, which jdesk makes from two settings | `plan`         |

- A new chat starts in the mode that asks first. So does a chat whose saved mode is not one that `offers_mode` knows, and a chat that was handed over.
- `complete_modes` adds a mode that a session does not list as one. The helper also runs it over the stored lists when it starts, so a chat that sleeps offers every mode.
- Codex plans with an option of its own, `collaboration_mode`. The mode `plan` is that option together with `read-only`, and `mode_setting` gives both requests. Any other mode turns planning off again.

## Writing a text

A [summary](chat-states.md#summaries) is written in a session that belongs to no chat and runs in an empty folder. It gets no MCP server of jdesk's. `text_session` leaves out the agent's tools and the user's own set-up, as far as the agent can. The session is in the mode where the agent asks before it acts, and every request of it is refused.

| Agent       | Left out                                                                                                    | Stays                                                                                       |
| ----------- | ----------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------- |
| Claude Code | Every tool, the user's settings, `CLAUDE.md`, hooks and MCP servers. No file of the session is kept         | Nothing known                                                                               |
| Codex       | The shell, web search, apps, plugins, hooks, skills and its own MCP servers. No file of the session is kept | A tool for edits, which has to ask first, and the user's own `AGENTS.md`                    |
| Antigravity | Nothing                                                                                                     | Its tools, the user's own set-up and the session. It can write in its folder without asking |

## Asking for the figures

An agent tells how much of its plan is used as a turn runs in jdesk. What is used outside jdesk is only known by asking, so the helper asks too, in a session of its own that belongs to no chat and runs in an empty folder:

| Agent       | What is sent                               | Session                                                                    |
| ----------- | ------------------------------------------ | -------------------------------------------------------------------------- |
| Claude Code | `quota/status`                             | A new one without the user's settings, so no hook or MCP server is started |
| Codex       | `quota/status`                             | A new one                                                                  |
| Antigravity | The prompt `/usage`, which costs no tokens | The same one each time, because Antigravity keeps every session it opens   |

It asks when a client asks for `usage.get` and the figures are over 5 minutes old. An open Usage panel asks for it once a minute. It also asks after a turn, by the same rule.

The session takes a place among the chats that are awake. With no free place nothing is sent. Only one agent is asked at a time, and one whose answer was no use is left alone for 15 minutes. The old figures stay then.

## The user's own skills

A slash command can be a skill that the user made. Claude ends the description of such a command with `(user)`. Codex says only that a command is a skill, with a `$` in front of its name, and Antigravity says nothing. For these two the helper compares the commands with the names of the folders where the user keeps skills:

| Agent       | Folders in the home folder                                                                    |
| ----------- | --------------------------------------------------------------------------------------------- |
| Codex       | `.agents/skills`, `.codex/skills`                                                             |
| Antigravity | `.agents/skills`, `.gemini/skills`, `.gemini/config/skills`, `.gemini/antigravity-cli/skills` |

`skill_folders` in the trait lists them. A command with the name of a folder there gets the source `user`. A folder that is a link counts, and a missing one is normal. Only names are read, and no file is opened. The names are read each time an agent sends its commands, and for each `agents.list`.

When an agent marks its skills with `$`, a command without it is something else, even with the same name.

## The user's set-up

`setup_files` in the trait names what `setup.get` reads of each agent, as paths from the home folder. The parsers are in `crates/jdesk-core/src/setup.rs`. No file with a sign-in is opened.

| Item         | Claude              | Codex                                      | Antigravity                                      |
| ------------ | ------------------- | ------------------------------------------ | ------------------------------------------------ |
| Instructions | `.claude/CLAUDE.md` | `.codex/AGENTS.md`                         | `.gemini/GEMINI.md`, or else `.gemini/AGENTS.md` |
| Skills       | `.claude/skills`    | The folders [above](#the-users-own-skills) | The folders [above](#the-users-own-skills)       |
| MCP servers  | `.claude.json`      | `.codex/config.toml`                       | `.gemini/config/mcp_config.json`                 |

- **Instructions.** A line such as `@notes/style.md` pulls another file into Claude's. Another agent's text is the same when it equals Claude's as it is written, or with those files written out. Only Markdown files are opened for this. Empty lines don't count.
- **Skills.** A skill is a folder with a `SKILL.md`. Skills that come with a plugin are not looked for.
- **MCP servers.** Only their names are used here. The servers of a chat's folder are not in the check.

## Subagents with a session of their own

Claude and Codex report a subagent this way when the client declares `subagents`.

- `subagent_update` announces the subagent and tells when it is done. Its messages and tool calls come under its own session ID.
- `subagent.agent_tool_id` is the agent's ID for the call that started the subagent. It comes from the ID of the first prompt.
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

### Thoughts

Claude sends its thoughts only when `CLAUDE_CODE_THINKING_DISPLAY` is `summarized`, so the command sets it.

## Codex

### Sign-in

`session/new` looks at the stored sign-in by itself, and gives the error code -32000 when there is none. A sign-in that was taken back shows with the first prompt.

`authenticate` has Codex renew its sign-in with OpenAI, which takes two to four seconds. Only an agent that works beside the chats is asked for it, so that "Check" in the settings tells whether the sign-in still works. `CodexAgent` names the method `chat-gpt-device-code` and a limit of 15 seconds.

```mermaid
flowchart TD
  call["authenticate with chat-gpt-device-code"] --> works{Does the stored sign-in work?}
  works -- yes --> reply[A reply in about two seconds]
  works -- no --> fails[An error at once]
  fails --> needed[The user has to sign in again]
```

The method would show a page with a code, for a client that says it can show one. The helper does not say so, and the adapter then gives an error. The method `chat-gpt` opens a browser page, so it is never used.

### Instructions of a repo

Codex reads `AGENTS.md`. It reads `CLAUDE.md` only when a setting names it as a fallback, so the command carries that setting in `CODEX_CONFIG`. It holds for one process, and the user's own Codex settings are not changed.

### Questions

Codex asks questions only in its plan mode unless the feature `default_mode_request_user_input` is on. `CODEX_CONFIG` turns it on for the process. The adapter then sends a question as `elicitation/create`, and the turn waits for the answer. Codex marks the feature as under development, so a new version of the adapter can change it.

### Tool calls

- **Printed text.** What a command prints comes in pieces, in `_meta.terminal_output_delta`. `CodexAgent` joins them into the call's output. Up to 4 KB, the row has each piece at once. A longer text is written when the command ends.
- **Refused calls.** A call that the user refuses gets no update of its own. When the turn ends as `cancelled`, each call that still waits for an answer or for news after one gets the status `cancelled`.

### Quota

A pool can have no meter. The pool `credits` has only a state, such as `exhausted`.

Codex has no `/usage` command over ACP. The text would go to the model as a prompt and cost tokens, so it is never sent.

## Antigravity

### Modes

`accept-edits` says that it covers the workspace. It also writes outside it with no question, and so does `auto`. The picker says so for both. Antigravity has no mode that never asks.

### Quota

Antigravity tells of its plan only when it gets the prompt `/usage`, which costs no tokens. `quota_command` names it. The helper [asks for the figures](#asking-for-the-figures) with it.

`quota_from_text` reads the limits out of the reply. A limit there is what remains, and a meter holds what is used. Text with no limit that can be read gives nothing, so that the last known figures can stay.

### Questions

Antigravity asks with its own tool `ask_question`, which a client can't answer. It then says the question again as text and ends its turn. The call becomes a [question that stands](chat-states.md#requests), in the form that Claude gives one:

- a field for each question, with one choice or several, and a field for another answer beside it
- `(Recommended) ` in front of a choice is shown, and is left out of the answer

The call gets no row of its own. A call whose arguments can't be read stays a tool call.

### Subagents

The call to `invoke_subagent` makes the row, with the role as its title, and the type, the model and the prompt. `subagent.agent_session_id` holds the ID of that call.

- A subagent's own calls arrive in the chat's session, or are not sent at all. Their IDs have the form `<subagent>:<call>`, where the first part is a UUID.
- Nothing joins that UUID to the call that started the subagent. With one subagent that has made no call yet, the calls are its own. With several, they belong to the one whose role or prompt has a word that is in the first call and in no other's. If that isn't clear, the calls get a row without a title, whose `agent_session_id` is the UUID.
- The row is `idle` once the turn has ended, because nothing tells when a subagent is done.
- What a subagent says is not sent. Its answer reaches the chat only through its parent.

## Adapters

Claude and Codex speak ACP through adapters, which are npm packages. `adapters/package.json` pins both at exact versions, and `pnpm install` fetches them with the repo's other packages. pnpm takes no version that is less than a day old. [Operations](operations.md#updating-an-adapter) has the command that moves the Claude one to another version.

| Package                                 | Version | Made for            | Oldest it takes | Variable with the program |
| --------------------------------------- | ------- | ------------------- | --------------- | ------------------------- |
| `@agentclientprotocol/claude-agent-acp` | 0.120.1 | Claude Code 2.1.355 | 2.1.327         | `CLAUDE_CODE_EXECUTABLE`  |
| `@agentclientprotocol/codex-acp`        | 2.18.0  | Codex 0.180.0       | 0.166.0         | `CODEX_PATH`              |

`JDESK_ADAPTERS` names the folder whose `node_modules` holds them. `node` comes from the login shell's `PATH`.

npm offers a copy of each agent with its adapter, as optional packages. `ignoredOptionalDependencies` in `pnpm-workspace.yaml` keeps them out.

### The user's own programs

jdesk runs the `claude`, `codex` and `agy` that the user installed. `find_agent` in `environment.rs` looks for all three in the same way: on the login shell's `PATH`, then in `~/.local/bin`. It passes over the drives of Windows, because a program there runs in Windows. The path is that of the link and not of what the link leads to, so an update of the agent takes effect at the next start of a chat's agent.

`agents.rs` compares the version that `claude --version` or `codex --version` prints with two others. Both come from the installed packages:

- **The oldest that the adapter takes** is in the adapter's own `package.json`. An older agent is not started.
- **The one that the adapter was made for** is in the `package.json` of the package it depends on. It is the version that jdesk was tested with. A newer agent runs, and the Settings page names the tested version.

A version is asked for once for each file. An agent that does not tell its version is started. Antigravity has no adapter, so its version is not compared.

| `problem`       | Reason                                         |
| --------------- | ---------------------------------------------- |
| `not_installed` | The program was not found                      |
| `no_node`       | `node` is not on the `PATH`                    |
| `no_adapter`    | The adapter was not found                      |
| `too_old`       | The adapter needs a newer version of the agent |

**An agent that is installed later** is found with no restart. The programs are looked for at each request. While an agent or Node is missing, `agents.list` has the login shell read again in the background, once a minute at most, because its `PATH` can be another one by then. `agents.check` reads it at once.

Each segment records the version of the adapter in `adapter_version` and that of the agent in `engine_version`.

Some of what the helper reads belongs to the adapters and not to ACP, so a new version can change it: `_session/read`, the `_meta` fields and `cumulativeUsage`. The same goes for the fields of `claude agents --json` and for Codex's `thread_active_writer`. [Chats from outside](flows/outside-chats.md#a-prompt) has what they are for.

## The introduction

An agent knows nothing of jdesk by itself, and Claude Code takes the session for one with nobody there. So each request that opens a chat's session adds a short text to the agent's own instructions. `introduction` in `crates/jdesk-core/src/introduction.rs` has it. It says that the user is there, what the interface can draw, that artefacts are files in a folder of the chat, and how a page [gives what the user filled in](artefacts.md#answers). A session that only [writes a text](#writing-a-text) gets none.

| Agent            | Where the text goes                                                    |
| ---------------- | ---------------------------------------------------------------------- |
| Claude and Codex | `systemPrompt` with the mode `append`                                  |
| Antigravity      | `_meta.antigravity.systemPrompt.append`. It passes over the other form |

A session that belongs to no chat gets none. No file of an agent is changed.

**An older session.** Claude and Codex keep the instructions that a session was first opened with, and pass over the ones that come when it is opened again. So a session from outside, or one that was opened with an earlier text, gets the present text once as a text block in front of the next prompt.

- `segment.introduction` holds a hash of the text that the session has. A new session has it from the start. In any other, the block goes out when the hash is not that of the present text.
- The hash is saved once the agent has taken the prompt: it said or did something, or the turn ended with no error and no cancel. After a prompt that failed before that, the next one has the block again.
- A message that goes [into a turn](chat-states.md#a-message-for-the-turn-that-runs) has the block when the session still lacks it. The hash is saved once the agent has taken that message.
- A prompt that starts with `/` goes without it, because an agent looks for a command only at the start of the first block. The prompt after it has the block.
- A copy of a session has what the session was told. So has the next part of a chat that stays in the same session.

The block is a `<system-reminder>` that starts with a fixed line about jdesk. Claude Code and its adapter hide such a block. Codex gives it back in a history, so `without_introduction` takes it out of every prompt that is read. The message of the prompt never has it. The trace does. `Introducing` in `crates/jdesk/src/chats/introducing.rs` decides when it goes.
