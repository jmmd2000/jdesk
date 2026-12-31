---
title: jdesk system docs
tags: [ai_made, jdesk, docs]
---

# jdesk system docs

jdesk is a desktop app for chatting with Claude Code, Codex and Antigravity from one window. A helper written in Rust runs as a service in WSL, and an interface built with SvelteKit runs in a browser. The helper starts, keeps a database with backups and reports its own state. It runs no agents and has no API yet. The interface starts chats, sends messages, answers approvals and questions, shows chats that were started outside jdesk, searches the text of every chat, shows usage, changed files and artefacts in panels that can be moved, and runs against a fake helper with made-up chats.

These docs describe the commit before the one that last changed them (2026-12-31, version 0.1.0). Where the code and an older doc disagree, the code wins.

## Quick facts

| Fact                 | Value                                                                                           |
| -------------------- | ----------------------------------------------------------------------------------------------- |
| Repo                 | Default branch `main`                                                                           |
| Version              | `package.json` at the root, and `Cargo.toml` at the root                                        |
| Language and runtime | Rust 1.97 for the helper. TypeScript on Node 26 for the tooling                                 |
| Frameworks           | SvelteKit 2 with the static adapter, Svelte 5                                                   |
| Database             | SQLite, one migration                                                                           |
| Tests                | Rust and Vitest unit tests, tests that run the helper as a process, and a Playwright smoke test |
| Error tracking       | None                                                                                            |
| Where it runs        | The PC it is built on. It is not deployed                                                       |
| Deploy               | None                                                                                            |

## The whole system

```mermaid
flowchart LR
  Interface["Interface in a browser (ui/)"] --> Helper["Helper (crates/jdesk)"]
  Helper --> Core["Chat logic (crates/jdesk-core)"]
  Helper --> Store["Record on disk (crates/jdesk-store)"]
```

The interface talks only to the helper. The helper uses the two libraries. Today the helper and the store do real work, the chat logic is empty, and the interface and the helper are not joined yet.

## Map of the docs

- [Architecture](architecture.md): the crates and folders, and which may use which.
- [Interface](interface.md): the folders, the connection, the rows, the thread, chats from outside, the archive, search, the set-up check, messages, approvals and questions, the Desk, the panels, usage, changes, artefacts, how HTML artefacts are kept apart and the content policy.
- [Config](config.md): every environment variable, the instances and what the data folder holds.
- [Operations](operations.md): local set-up, running the helper, installing and uninstalling, commands, the commit hooks and the tests.
- [Decisions](decisions.md): why things are the way they are, and the alternatives turned down.

A part of the build adds a page when it builds the thing the page describes.

## Where things live

| Path                 | What it holds                                         |
| -------------------- | ----------------------------------------------------- |
| `crates/jdesk`       | The helper program and its command line               |
| `crates/jdesk-core`  | Chat logic with no files, network or clock of its own |
| `crates/jdesk-store` | The database, content files, traces and backups       |
| `ui`                 | The interface                                         |
| `scripts`            | Scripts the hooks run                                 |
| `packaging`          | The systemd unit and the Windows scripts              |
| `docs/system`        | These docs                                            |
