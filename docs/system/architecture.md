---
title: Architecture
tags: [ai_made, jdesk, docs]
---

# Architecture

jdesk has two halves: a helper and an interface.

- The **helper** is a Rust program. It will run as a user service in WSL, start the agents, keep the record and serve the interface.
- The **interface** is a SvelteKit app built to static files. It draws everything and knows nothing about any agent's own formats.

## Crates

The helper is a Cargo workspace with three crates. The split keeps logic, data access and the outside world apart.

```mermaid
flowchart TD
  jdesk["jdesk (program)"] --> core["jdesk-core (library)"]
  jdesk --> store["jdesk-store (library)"]
  store --> core
```

An arrow means "may use". Nothing points back up.

| Crate         | Kind    | Holds                                              | Rule                                                         |
| ------------- | ------- | -------------------------------------------------- | ------------------------------------------------------------ |
| `jdesk-core`  | library | Chat logic and the types of the record             | No async code, no files, no network and no clock of its own  |
| `jdesk-store` | library | The database, content files, traces and backups    | Plain blocking calls. Uses `jdesk-core` for the record types |
| `jdesk`       | program | Start-up, the agents, the API and the command line | The only crate with an async runtime                         |

Today `jdesk` prints its version, and the two libraries are empty. The arrows above are the rule each later change follows. `Cargo.toml` gains each dependency when the first code needs it.

## Interface

`ui/` is a pnpm workspace package. It is a single-page app: `src/routes/+layout.ts` turns server rendering off, and the static adapter writes a fallback page for every path. The helper has no Node server, so nothing renders on a server.

## Lints

`Cargo.toml` at the root sets the lints for every crate: no `unsafe` code, no `unwrap`, no `dbg!` and no `todo!`. Tests may use `unwrap`. ESLint limits file length, complexity, nesting depth and parameters in the interface.
