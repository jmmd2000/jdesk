---
title: Architecture
tags: [ai_made, jdesk, docs]
---

# Architecture

jdesk has two halves: a helper and an interface.

- The **helper** is a Rust program. It runs as a user service in WSL. It will start the agents, keep the record and serve the interface.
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

`jdesk-core` is still empty. The arrows above are the rule each later change follows.

## What the helper does at start

```mermaid
flowchart TD
  settings[Read and check the settings] --> folder[Open the data folder]
  folder --> lock[Take the lock]
  lock --> database[Open the database and migrate it]
  database --> crashed{Did the last run crash?}
  crashed -- yes --> check[Check the whole database]
  crashed -- no --> shell
  check --> shell[Read the login shell's environment]
  shell --> socket[Open the status socket]
  socket --> ready[Ready]
```

Each step stops the helper with a clear message when it fails, except the login shell: if the shell does not answer in 20 seconds, the helper uses the last environment it read.

Once ready, the helper wakes every hour. It makes a backup if none was made today, and checks the whole database if a week has passed since the last check. A failure in either is logged and shown by `jdesk status`, and the helper keeps running.

On SIGTERM or SIGINT the helper clears its "running" mark and stops. A start that finds the mark still set knows the last run crashed.

## Modules

| Module in `jdesk` | Job                                                                                             |
| ----------------- | ----------------------------------------------------------------------------------------------- |
| `config`          | Reads and checks the settings                                                                   |
| `environment`     | Asks the login shell for its environment, between two markers, and finds programs on its `PATH` |
| `lock`            | The lock that keeps one helper to a data folder                                                 |
| `log`             | The helper's log file, with a size limit                                                        |
| `crash`           | Writes a record of each panic                                                                   |
| `serve`           | Start-up, the hourly upkeep and the clean stop                                                  |
| `control`         | The local socket and its two messages                                                           |
| `status`          | What `jdesk status` reports, and its warnings                                                   |
| `backup_access`   | Reads who can open a backup folder on a Windows drive                                           |
| `hold`            | Passes a WSL session's variables to the service, starts it and keeps the session open           |
| `install`         | `jdesk install` and `jdesk uninstall`, with the record of what was changed                      |

| Module in `jdesk-store` | Job                                                                  |
| ----------------------- | -------------------------------------------------------------------- |
| `folders`               | The data folder, its tier and the wipe guard                         |
| `database`              | Opening the database, migrations, the full check and table sizes     |
| `backup`                | The copy before a migration, the daily copy and which copies to keep |
| `sizes`                 | Folder sizes and free space                                          |

## What starts the helper

A WSL service runs only while its distro runs, and Windows starts no distro at sign-in. A task in Windows Task Scheduler does it.

```mermaid
sequenceDiagram
  participant Task as Windows task
  participant Hold as jdesk hold
  participant Systemd as systemd (user)
  participant Helper as jdesk serve
  Task->>Hold: wsl.exe starts the distro and runs it
  Hold->>Hold: write windows.env
  Hold->>Systemd: start jdesk.service
  Systemd->>Helper: start with windows.env
  Note over Task,Hold: hold stays running, so WSL stays up
  Hold-->>Task: the distro stopped
  Task->>Task: wait 10 seconds, then start again
```

`windows.env` holds three variables that WSL gives to a session and not to a service. `WSL_INTEROP` and `WSL_DISTRO_NAME` let a Linux program start a Windows one, and `PATH` holds the Windows folders. The helper's login shell adds its own folders to that `PATH`.

The unit has no `[Install]` section, so systemd does not start the helper at boot. A helper started at boot would run before `windows.env` exists.

`jdesk hold` ends when a newer session has replaced `windows.env`, or when the uninstaller has removed it.

systemd restarts the helper after a crash. The wait grows from 2 seconds to 5 minutes.

## Backups

A copy is made with SQLite's online backup inside the data folder, checked, and then copied to the backup folder. The backup folder may be on a Windows drive, where SQLite's own file locking can't be trusted, so SQLite never opens a file there.

The daily copies kept are the three newest and one weekly copy. The weekly copy is the earliest copy of the most recent week that has a copy older than those three. With a backup every day it is between three and ten days older than the newest.

## Interface

`ui/` is a pnpm workspace package. It is a single-page app: `src/routes/+layout.ts` turns server rendering off, and the static adapter writes a fallback page for every path. The helper has no Node server, so nothing renders on a server. [Interface](interface.md) describes its parts.

## Lints

`Cargo.toml` at the root sets the lints for every crate: no `unsafe` code, no `unwrap`, no `dbg!` and no `todo!`. Tests may use `unwrap`. ESLint limits file length, complexity, nesting depth and parameters in the interface.
