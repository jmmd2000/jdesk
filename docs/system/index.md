---
title: jdesk system docs
tags: [ai_made, jdesk, docs]
---

# jdesk system docs

jdesk is a desktop app for chatting with Claude Code, Codex and Antigravity from one window. A helper written in Rust runs as a service in WSL, and an interface built with SvelteKit runs in a browser or in a window of its own. The helper keeps a database with backups, serves the interface and answers its API. It can run a chat in each of the three agents. The interface starts chats, sends messages, answers approvals and questions, and shows usage, changed files and artefacts in panels that can be moved. It also has summaries, handovers, search, an archive, the chats that were started outside jdesk and a check of what each agent has set up. A chat can start subagents in the other two agents.

These docs describe the commit before the one that last changed them (2026-12-31, version 0.1.0). Where the code and an older doc disagree, the code wins.

## Quick facts

| Fact                 | Value                                                                                                                           |
| -------------------- | ------------------------------------------------------------------------------------------------------------------------------- |
| Repo                 | Default branch `main`                                                                                                           |
| Version              | `package.json` at the root, for the helper and the window too. The crates have none of their own                                |
| Language and runtime | Rust 1.97 for the helper. TypeScript on Node 26 for the tooling                                                                 |
| Frameworks           | Axum for the API. SvelteKit 2 with the static adapter, Svelte 5. Tauri 2 for the window                                         |
| Database             | SQLite, 37 migrations                                                                                                           |
| Tests                | Rust and Vitest unit tests, tests that run the helper as a process, Playwright tests, and tests by hand against the real Claude |
| Error tracking       | None                                                                                                                            |
| Where it runs        | The PC it is installed on. It is not deployed                                                                                   |
| Deploy               | None. A tag makes a draft release on GitHub                                                                                     |

## The whole system

```mermaid
flowchart LR
  Interface["Interface in a browser (ui/)"] -- WebSocket --> Helper["Helper (crates/jdesk)"]
  Helper -- "ACP, in a systemd scope" --> Agent["Agent process, one per chat"]
  Helper --> Core["Chat logic and record types (crates/jdesk-core)"]
  Window["Window (desktop/)"] -- shows --> Interface
  Helper --> Store["Record on disk (crates/jdesk-store)"]
```

The interface talks only to the helper. The helper uses the two libraries, and talks to each agent over ACP.

## Map of the docs

- [Architecture](architecture.md): the crates and folders, and which may use which.
- [Interface](interface.md): the folders, the connection, the rows, the thread, chats from outside, the archive, search, the set-up check, messages, approvals and questions, the Desk, the panels, usage, changes, artefacts, how HTML artefacts are kept apart and the content policy.
- [Data model](data-model.md): the tables, how rows are written and read, and the migrations.
- [Chat states](chat-states.md): the phases of a chat, its rules, and the way from an agent's line to a row.
- [Agents](agents.md): what the standard agent covers, what each of the three adds, sign-in, modes, the user's set-up and the pinned adapters.
- [MCP servers](mcp-servers.md): the list that every agent gets, what an agent has already, and where the tokens are.
- [API](api.md): the routes, and every message on the WebSocket.
- [Auth and security](auth-and-security.md): sign-in, the cookie, the header checks and the content policy.
- [Artefacts](artefacts.md): the files agents make to be looked at, their versions, and the port that shows a page.
- [Connecting](flows/connecting.md): the steps of a sign-in and of catching up.
- [One turn](flows/one-turn.md): the steps of a prompt, its reply and an approval, and what happens when a chat wakes.
- [Handover](flows/handover.md): how a chat goes on with another agent, and the text that goes with it.
- [Subagents in other agents](flows/cross-agent-subagents.md): how a chat has another agent do a part of its work, and the limits on that.
- [Chats from outside](flows/outside-chats.md): how a chat from a terminal is listed, read, followed and continued, in the same session or in a copy.
- [Alerts and staying awake](alerts.md): which news becomes a Windows alert, where a click leads, and what keeps the PC awake.
- [The window](window.md): how the Windows window finds the helper, signs in and treats links.
- [Config](config.md): every environment variable, the instances and what the data folder holds.
- [Logs](logs.md): what each log holds, how to read it, and what is left out of it.
- [Performance](performance.md): the times that count as slow, how to measure them, and the last numbers.
- [Operations](operations.md): local set-up, running the helper, installing and uninstalling, making a release, rebuilding a chat, updating an adapter, commands, the commit hooks and the tests.
- [Decisions](decisions.md): why things are the way they are, and the alternatives turned down.

A part of the build adds a page when it builds the thing the page describes.

## Where things live

| Path                 | What it holds                                                                            |
| -------------------- | ---------------------------------------------------------------------------------------- |
| `crates/jdesk`       | The helper program and its command line                                                  |
| `crates/fake-agent`  | An agent for the tests, which does what a script file says                               |
| `crates/jdesk-core`  | The chat logic, and the types of the record and the API. No files, network or clock      |
| `crates/jdesk-store` | The database, content files, traces and backups                                          |
| `adapters`           | The pinned versions of the agents' adapters                                              |
| `ui`                 | The interface                                                                            |
| `desktop`            | The Windows window                                                                       |
| `scripts`            | Scripts the hooks, the type check and a release run, and the one that updates an adapter |
| `packaging`          | The systemd unit, the Windows scripts and a release's `install`                          |
| `docs/system`        | These docs                                                                               |
