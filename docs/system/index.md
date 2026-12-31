---
title: jdesk system docs
tags: [ai_made, jdesk, docs]
---

# jdesk system docs

jdesk is a desktop app for chatting with Claude Code, Codex and Antigravity from one window. A helper written in Rust runs as a service in WSL, and an interface built with SvelteKit runs in a browser. The repo holds the skeleton of both and no working app yet.

These docs describe commit `9047420` (2026-12-31, version 0.1.0). Where the code and an older doc disagree, the code wins.

## Quick facts

| Fact                 | Value                                                           |
| -------------------- | --------------------------------------------------------------- |
| Repo                 | Default branch `main`                                           |
| Version              | `package.json` at the root, and `Cargo.toml` at the root        |
| Language and runtime | Rust 1.97 for the helper. TypeScript on Node 26 for the tooling |
| Frameworks           | SvelteKit 2 with the static adapter, Svelte 5                   |
| Database             | None yet                                                        |
| Tests                | Rust unit tests. None written yet                               |
| Error tracking       | None                                                            |
| Where it runs        | The PC it is built on. It is not deployed                       |
| Deploy               | None                                                            |

## The whole system

```mermaid
flowchart LR
  Interface["Interface in a browser (ui/)"] --> Helper["Helper (crates/jdesk)"]
  Helper --> Core["Chat logic (crates/jdesk-core)"]
  Helper --> Store["Record on disk (crates/jdesk-store)"]
```

The interface talks only to the helper. The helper uses the two libraries. Today each box is a skeleton: the helper prints its version, the libraries are empty and the interface is one page.

## Map of the docs

- [Architecture](architecture.md): the crates and folders, and which may use which.
- [Operations](operations.md): local set-up, commands, the commit hooks and the tests.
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
| `docs/system`        | These docs                                            |
