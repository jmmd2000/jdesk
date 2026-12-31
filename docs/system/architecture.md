---
title: Architecture
tags: [ai_made, jdesk, docs]
---

# Architecture

jdesk has two halves: a helper and an interface.

- The **helper** is a Rust program. It runs as a user service in WSL. It keeps the record, serves the interface and answers its API. It will start the agents.
- The **interface** is a SvelteKit app built to static files. It draws everything and knows nothing about any agent's own formats.

## Crates

The repo is a Cargo workspace. The helper is three of its crates. The split keeps logic, data access and the outside world apart.

```mermaid
flowchart TD
  jdesk["jdesk (program)"] --> core["jdesk-core (library)"]
  jdesk --> store["jdesk-store (library)"]
  store --> core
```

An arrow means "may use". Nothing points back up.

A fourth crate, `fake-agent`, is a program for the tests. It speaks ACP and does what a script file says. It uses none of the other three.

| Crate         | Kind    | Holds                                               | Rule                                                         |
| ------------- | ------- | --------------------------------------------------- | ------------------------------------------------------------ |
| `jdesk-core`  | library | The types of the record and the API, and chat logic | No async code, no files, no network and no clock of its own  |
| `jdesk-store` | library | The database, content files, traces and backups     | Plain blocking calls. Uses `jdesk-core` for the record types |
| `jdesk`       | program | Start-up, the agents, the API and the command line  | The only crate with an async runtime                         |

The helper does not use the chat logic, the traces or the content files yet.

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
  shell --> socket[Open the local socket and the port]
  socket --> threads[Start the writer thread and the API]
  threads --> ready[Ready]
```

Each step stops the helper with a clear message when it fails, except the login shell: if the shell does not answer in 20 seconds, the helper uses the last environment it read.

Once ready, the helper wakes every hour. It deletes content files that no row names, makes a backup if none was made today, and checks the whole database if a week has passed since the last check. A failure in either is logged and shown by `jdesk status`, and the helper keeps running.

The helper stops with an error if the writer thread or the API ends by itself. systemd then starts it again.

On SIGTERM or SIGINT the helper clears its "running" mark and stops. A start that finds the mark still set knows the last run crashed.

## Threads

```mermaid
flowchart LR
  client[Client task, one per browser tab] -- read --> readers[Up to four read-only connections]
  upkeep[Hourly timer] -- "backup, check" --> writer[Writer thread]
  writer -- "changed, gone" --> client
  readers --> database[(jdesk.sqlite)]
  writer --> database
```

One thread owns the only connection that writes. It takes one command at a time, so each write has its own change number, and every client is told of the writes in that order. A backup and the weekly check run there too, and a write waits until they end.

Reads run on blocking threads, at most four at a time. The rest of the helper runs on one async thread.

## Modules

| Module in `jdesk` | Job                                                                                             |
| ----------------- | ----------------------------------------------------------------------------------------------- |
| `config`          | Reads and checks the settings                                                                   |
| `environment`     | Asks the login shell for its environment, between two markers, and finds programs on its `PATH` |
| `lock`            | The lock that keeps one helper to a data folder                                                 |
| `log`             | The helper's log file, with a size limit                                                        |
| `crash`           | Writes a record of each panic                                                                   |
| `serve`           | Start-up and the clean stop                                                                     |
| `upkeep`          | The daily backup and the weekly check                                                           |
| `writer`          | The writer thread, and the messages it sends to every client                                    |
| `readers`         | The read-only connections                                                                       |
| `api`             | The HTTP server: header checks, sign-in, health, the interface's files and the WebSocket        |
| `control`         | The local socket's messages, and how a command sends one                                        |
| `control_server`  | The helper's answers on the local socket                                                        |
| `scope`           | Tells whether a process runs inside a chat's scope                                              |
| `private_file`    | Writes a file only its owner can read                                                           |
| `random`          | Makes the random tokens and IDs                                                                 |
| `status`          | What `jdesk status` reports, and its warnings                                                   |
| `backup_access`   | Reads who can open a backup folder on a Windows drive                                           |
| `hold`            | Passes a WSL session's variables to the service, starts it and keeps the session open           |
| `install`         | `jdesk install` and `jdesk uninstall`, with the record of what was changed                      |

| Module in `jdesk-core` | Job                                                                          |
| ---------------------- | ---------------------------------------------------------------------------- |
| `record`               | The rows of the record, and the patch that changes one                       |
| `api`                  | The messages of the API                                                      |
| `chat`                 | A chat's state and the rules that move it. See [Chat states](chat-states.md) |
| `agent`                | What differs between agents, and a standard agent                            |
| `translate`            | Reads the standard ACP messages                                              |
| `line`                 | A line from an agent, its row IDs, and the requests that wait for a reply    |
| `change`               | What a line or a step changes in the record                                  |
| `recorder`             | Turns changes into writes to rows                                            |

| Module in `jdesk-store` | Job                                                                  |
| ----------------------- | -------------------------------------------------------------------- |
| `folders`               | The data folder, its tier and the wipe guard                         |
| `database`              | Opening the database, migrations, and the full check                 |
| `backup`                | The copy before a migration, the daily copy and which copies to keep |
| `backup_content`        | The content files in the backup folder                               |
| `tables`                | The columns of each record table                                     |
| `write`                 | One write: patches in, changed rows out                              |
| `content`               | Content files and their sweep                                        |
| `growing`               | The text of a message still being written                            |
| `record_writer`         | Carries out the recorder's writes and moves large content into files |
| `trace`                 | The raw lines of each segment                                        |
| `read`                  | The read-only connection: pages of rows, and table sizes             |
| `sizes`                 | Folder sizes and free space                                          |

## What starts the helper

A WSL service runs only while its distro runs, and Windows starts no distro at sign-in. A task in Windows Task Scheduler does it. The task runs `packaging/windows/start-wsl.js`, which has no window.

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

A new session, such as after a sign-out, writes the file again while the helper runs. systemd reads it only when the helper starts, so the helper has code that reads it again at the start of each agent. No agent starts yet.

The unit has no `[Install]` section, so systemd does not start the helper at boot. A helper started at boot would run before `windows.env` exists.

`jdesk hold` ends when a newer session has replaced `windows.env`, or when the uninstaller has removed it.

systemd restarts the helper after a crash. The wait grows from 2 seconds to 5 minutes.

## Backups

A copy is made with SQLite's online backup inside the data folder, checked, and then copied to the backup folder. The backup folder may be on a Windows drive, where SQLite's own file locking can't be trusted, so SQLite never opens a file there.

The content files that the copy's rows name go first, to `content/` in the backup folder. A file is copied once. The `backup_file` table knows which files are there, so a backup never lists the folder. A file is deleted when no kept copy of the database can name it, so every kept copy restores in full. A content file that is gone from the data folder is logged, and the backup is made without it.

The daily copies kept are the three newest and one weekly copy. The weekly copy is the earliest copy of the most recent week that has a copy older than those three. With a backup every day it is between three and ten days older than the newest.

## Interface

`ui/` is a pnpm workspace package. It is a single-page app: `src/routes/+layout.ts` turns server rendering off, and the static adapter writes a fallback page for every path. The helper has no Node server, so nothing renders on a server.

`ui/src/lib/generated/api.ts` is made from the Rust types. See [API](api.md#types).

## Lints

`Cargo.toml` at the root sets the lints for every crate: no `unsafe` code, no `unwrap`, no `dbg!` and no `todo!`. Tests may use `unwrap`. ESLint limits file length, complexity, nesting depth and parameters in the interface.
