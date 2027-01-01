---
title: Architecture
tags: [ai_made, jdesk, docs]
---

# Architecture

jdesk has two halves: a helper and an interface.

- The **helper** is a Rust program. It runs as a user service in WSL. It keeps the record, starts the agents, serves the interface and answers its API.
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

[Agents](agents.md) says how each agent is started and what it does in its own way.

`desktop/` holds the Windows window, a crate outside the workspace. It uses none of the others. See [The window](window.md).

A folder beside the crates, `adapters/`, is a pnpm package that pins the adapters for Claude and Codex. It holds no code.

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
  socket --> cut[Mark what was running as cut short]
  cut --> scopes[End the agents an earlier run left]
  scopes --> threads[Start the API]
  threads --> look[Look for artefacts that changed]
  look --> ready[Ready]
```

Each step stops the helper with a clear message when it fails, except the login shell: if the shell does not answer in 20 seconds, the helper uses the last environment it read. The shell is read again while an [agent is missing](agents.md#the-users-own-programs).

Once ready, the helper wakes every hour. It deletes content files that no row names, makes a backup if none was made today, and checks the whole database if a week has passed since the last check. A failure in either is logged and shown by `jdesk status`, and the helper keeps running.

The helper stops with an error if the writer thread or one of its two ports ends by itself. It ends its agents first, as on any other stop. systemd then starts it again.

On SIGTERM or SIGINT the helper stops in these steps:

1. It refuses every new start. A client that asks for one gets `internal`.
2. It stops the scope of every agent, all at the same time.
3. It waits up to 8 seconds for the chats to save. A chat that was still starting is told to end its agent.
4. It stops the scopes again, for one that systemd made after step 2.
5. It stops the upkeep, saves the last text, and clears its "running" mark. A start that finds the mark still set knows the last run crashed.

A chat in the middle of a turn keeps what the agent said so far. The turn is marked as cut short, and its waiting prompts are held. The next prompt starts the agent again in the same session, and nothing is sent again by itself.

The steps take 35 seconds at most. systemd kills a helper that is still there after 45.

## Threads

```mermaid
flowchart LR
  client[Client task, one per browser tab] -- read --> readers[Up to four read-only connections]
  client -- "start, prompt, cancel, answer" --> chat[Chat task, one per chat]
  tick[One-second timer] -- "tick, sleep" --> chat
  watch[Artefact watcher] -- "new versions" --> writer
  chat <--> connection["Connection to the agent (acp)"]
  chat -- "writes" --> writer[Writer thread]
  upkeep[Upkeep thread] -- "sweep, backup, check" --> database
  writer -- "changed, stream, gone" --> client
  readers --> database[(jdesk.sqlite)]
  writer --> database
  writer --> index[(search.sqlite)]
  readers --> index
```

The writer thread writes the record. It takes one command at a time, so each write has its own change number, and every client is told of the writes in that order.

The sweep, the backup and the weekly check run on a thread of their own, which starts each hour and ends when they are done. It has a second connection that writes. SQLite lets one connection write at a time, so the upkeep writes in small steps with a pause between them, and copies the database from one snapshot. A chat never waits for a backup. It waits for one such step at most, however long the disk takes for it, because a write that gives up would cost the chat its turn. The upkeep gives up after 30 seconds, and does the work at its next run. The sweep looks for unused content files first. It then checks each one again, under the lock, before it deletes it.

A stop of the helper asks the upkeep to stop between two steps, and waits 5 seconds at most. A backup that was stopped is made at the next start.

A chat gets its task when it is first asked for something after a start of the helper, and keeps it while it sleeps. The task owns the chat's state. It takes one event at a time and carries out the effects in order. Requests come in on one queue and the agent's events on another. An agent with 256 events waiting is held up until the chat has caught up. The chat hears of an agent's exit after everything the agent said, however far behind it is. If lines are lost all the same, `trace_whole` in the chat's row is false.

Reads run on blocking threads, at most four at a time. The rest of the helper runs on one async thread.

## Agent processes

Each chat that is awake has one agent process, in a systemd scope of its own. The scope holds every process the agent starts, also one that leaves the agent's process group. It does not hold what an agent starts through systemd or Docker.

- **Start.** `systemd-run --user --scope` puts itself in a new scope and then becomes the agent. The helper's pipes lead straight to the agent, and the program and its arguments go as a list.
- **Name.** `jdesk-<instance>-<hash>-<chat>-<process number>.scope`. The instance is `daily`, `dev` or `test`, and the hash is of the data folder's path. A helper ends only scopes with its own instance and hash in the name.
- **Environment.** The login shell's, with the variables of the WSL session that is open now. `JDESK_ARTEFACTS` is the only `JDESK_` variable in it.
- **Memory.** The agent has an `oom_score_adj` of 800, so when memory runs out Linux ends an agent before the helper.
- **Left over.** A helper that starts ends every scope that an earlier run left before it takes a request. It ends them all at the same time, and tries three times when one stays.
- **End.** The agent is asked to close its session, its input is closed and the scope is stopped. A process still there after 5 seconds is killed. The helper then ends its own child too, for a scope that systemd has not made yet: the child joins its scope before it becomes the agent.

The helper offers an agent no access to files and no terminal in `initialize`, so an agent's commands run in its own scope.

**A busy scope.** The processes in the scope when the agent first tells of a tool call are the agent's own. A process that comes later and is still there with no turn open makes the scope busy, and the chat counts as working. The helper looks once a second and goes by two looks that agree.

## Chats that are awake

A chat takes a place before it wakes. The user's settings say how many places there are, or `JDESK_LIVE_LIMIT` when it is set. A new number counts at once, and a start also needs 1.3 GB of free memory: 300 MB for the chat and 1 GB in reserve. When either is short, the idle chat used least recently goes to sleep first. With no idle chat, the start is refused with `live_limit` or `low_memory`, and nothing is saved.

A chat and one of its [subagents in other agents](flows/cross-agent-subagents.md#places) that work take one place together.

A chat that has been idle for the time in the settings, or for `JDESK_IDLE_MINUTES` when it is set, goes to sleep too.

An agent that works beside the chats, such as one that is asked for its models or its plan, takes a place too. It takes only a free one, and no chat goes to sleep for it. A chat that needs the place meanwhile waits until the agent is done. The agent that is asked for [chats from outside](flows/outside-chats.md) takes no place, because that can take long.

## Modules

| Module in `jdesk` | Job                                                                                                                                                                                                              |
| ----------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `config`          | Reads and checks the settings                                                                                                                                                                                    |
| `login_shell`     | Keeps the login shell's environment, and reads it again to find what was installed since                                                                                                                         |
| `environment`     | Asks the login shell for its environment, between two markers, and finds programs on its `PATH`                                                                                                                  |
| `limits`          | When a chat sleeps and how many may be awake, from the environment and the user's settings                                                                                                                       |
| `lock`            | The lock that keeps one helper to a data folder                                                                                                                                                                  |
| `log`             | The helper's log file, with a size limit                                                                                                                                                                         |
| `log_words`       | What an error may say in the log                                                                                                                                                                                 |
| `report`          | The text that a user saves for someone who looks into a problem                                                                                                                                                  |
| `slow`            | Measures each request, and logs a slow one with what it waited for                                                                                                                                               |
| `crash`           | Writes a record of each panic                                                                                                                                                                                    |
| `serve`           | Start-up and the clean stop                                                                                                                                                                                      |
| `upkeep`          | The hourly sweep, the daily backup and the weekly check, on a thread of their own                                                                                                                                |
| `writer`          | The writer thread, and the messages it sends to every client                                                                                                                                                     |
| `chats`           | The supervisor: the task of each chat, the places for chats that are awake, and the tick                                                                                                                         |
| `acp`             | One connection to one agent: starts the process, opens the session, traces each line and gives its events. An agent that works beside the chats has a process there too, with no trace                           |
| `servers`         | The user's MCP servers, and what each agent gets of them. See [MCP servers](mcp-servers.md)                                                                                                                      |
| `setup`           | Reads what the user has set up in each agent, for the set-up check                                                                                                                                               |
| `windows`         | One part for each job: `alerts`, `awake`, `power_shell` and `screens` for the [alerts and staying awake](alerts.md), `scripts` for what the installer runs, and `folders` for a backup folder on a Windows drive |
| `trust`           | Lists what a folder would make an agent run, and compares it with what the user allowed                                                                                                                          |
| `git`             | Runs `git` in a folder, with a time limit                                                                                                                                                                        |
| `projects`        | Finds the repo that a folder is in                                                                                                                                                                               |
| `folder_files`    | Lists a folder's files for the `@` list                                                                                                                                                                          |
| `artefacts`       | Watches the artefacts folders and keeps the versions. See [Artefacts](artefacts.md)                                                                                                                              |
| `artefact_server` | The second port, which shows HTML artefacts                                                                                                                                                                      |
| `readers`         | The read-only connections                                                                                                                                                                                        |
| `api`             | The HTTP server: header checks, sign-in, health, content files, the interface's files and the WebSocket                                                                                                          |
| `control`         | The local socket's messages, and how a command sends one                                                                                                                                                         |
| `control_server`  | The helper's answers on the local socket                                                                                                                                                                         |
| `scope`           | Names, ends and watches the scopes, and tells whether a process runs inside one                                                                                                                                  |
| `skills`          | Marks the slash commands that are the user's own skills                                                                                                                                                          |
| `private_file`    | Writes a file only its owner can read                                                                                                                                                                            |
| `random`          | Makes the random tokens and IDs                                                                                                                                                                                  |
| `status`          | What `jdesk status` reports, and its warnings                                                                                                                                                                    |
| `backups`         | The folder of the daily backup, and whether a backup runs now                                                                                                                                                    |
| `backup_folder`   | Checks a folder that the user names for the backups, and makes it                                                                                                                                                |
| `backup_access`   | Reads who can open a backup folder on a Windows drive                                                                                                                                                            |
| `hold`            | Passes a WSL session's variables to the service, starts it and keeps the session open                                                                                                                            |
| `install`         | `jdesk install`, `jdesk background` and `jdesk uninstall`, with the record of what was changed                                                                                                                   |

| Module in `jdesk-core` | Job                                                                                           |
| ---------------------- | --------------------------------------------------------------------------------------------- |
| `record`               | The rows of the record, and the patch that changes one                                        |
| `api`                  | The messages of the API                                                                       |
| `chat`                 | A chat's state and the rules that move it. See [Chat states](chat-states.md)                  |
| `alert`                | Which news of a chat becomes an alert, and what it says. See [Alerts](alerts.md)              |
| `agent`                | What differs between agents, and a standard agent. See [Agents](agents.md)                    |
| `claude`               | Claude's own messages and ways                                                                |
| `codex`                | Codex's own messages and ways                                                                 |
| `antigravity`          | Antigravity's own messages and ways                                                           |
| `adapter`              | What the adapters for Claude and Codex have in common                                         |
| `subagents`            | Reads what is said of subagents that have a session of their own                              |
| `options`              | The models, effort levels, modes and commands of a session                                    |
| `attachment`           | The kinds and limits of the files that go with a prompt                                       |
| `artefact`             | The rows and kinds of artefacts                                                               |
| `settings`             | What the user has chosen for every window                                                     |
| `quota`                | Reads the figures of a plan                                                                   |
| `project`              | The one form of a repo's remote address                                                       |
| `mcp_server`           | One of the user's MCP servers: its check, and what a client, an agent and the trace get of it |
| `own_server`           | Reads the MCP servers in an agent's own config                                                |
| `user_server`          | Reads the user's servers in an agent's own config in full, with their secrets                 |
| `shared_server`        | Which of those are one server, and which can be used in every agent                           |
| `mcp_use`              | The MCP servers of a chat, with what its agent tells of them and its calls                    |
| `trust`                | Reads the hooks and servers in a settings file                                                |
| `summary`              | The text of a chat as a summary model gets it, and what the model is asked                    |
| `project_summary`      | The parts of a summary, and how those of the chats make the one of their project              |
| `handover`             | The text that tells a new session what was said before it                                     |
| `secrets`              | Hides secrets in a handover, a summary, the search and the lines of an agent                  |
| `replay`               | Runs a trace through the rules again, for a rebuild                                           |
| `translate`            | Reads the standard ACP messages                                                               |
| `line`                 | A line from an agent, its row IDs, and the requests that wait for a reply                     |
| `change`               | What a line or a step changes in the record                                                   |
| `recorder`             | Turns changes into writes to rows                                                             |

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
| `diff`                  | Makes a unified diff from the text before and after                  |
| `projects`              | Finds or makes the project of a repo                                 |
| `settings`              | What the user has chosen for every window                            |
| `server_images`         | The image of each MCP server that has one, by its name               |
| `shared_servers`        | The servers of the agents that are switched on for every agent       |
| `folder_trust`          | What the user allowed each folder to run                             |
| `artefacts`             | The artefacts and their versions                                     |
| `usage`                 | The plans' figures, and what a chat has used                         |
| `trace`                 | The raw lines of each segment                                        |
| `search`                | The index of the messages, and the search in it                      |
| `read`                  | The read-only connection: pages of rows, and table sizes             |
| `sizes`                 | Folder sizes and free space                                          |
| `stop`                  | The sign that asks slow work to stop                                 |

## What starts the helper

A WSL service runs only while its distro runs, and a distro runs only while it has a session. The helper is started by the first of these:

- `jdesk open`, from a terminal or from [the window](window.md), when the helper doesn't run.
- A task in Windows Task Scheduler at sign-in, when the user has turned the [background](operations.md#running-in-the-background) on. The task runs `packaging/windows/start-wsl.js`, which has no window.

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

`windows.env` holds variables that WSL gives to a session and not to a service. `WSL_INTEROP` names the task's session, through which a Linux program starts a Windows one. Without the task it is left out, and WSL then uses the distro's own way. `WSL_DISTRO_NAME` tells a program that it is in WSL, and `PATH` holds the Windows folders. `jdesk open` writes the last two. The helper's login shell adds its own folders to that `PATH`.

A new session, such as after a sign-out, writes the file again while the helper runs. systemd reads it only when the helper starts, so the helper reads it again at the start of each agent.

The unit has no `[Install]` section, so systemd does not start the helper at boot. A helper started at boot would run before `windows.env` exists.

`jdesk hold` ends when a newer session has replaced `windows.env`, or when the background has been turned off.

systemd restarts the helper after a crash. The wait grows from 2 seconds to 5 minutes.

## Backups

A copy is made with SQLite's online backup inside the data folder, checked, and then copied to the backup folder. The backup folder may be on a Windows drive, where SQLite's own file locking can't be trusted, so SQLite never opens a file there.

`Backups` in `jdesk` knows the folder: the one of `JDESK_BACKUP`, else the one the user chose, else the one inside the data folder. Only the last is made when it is missing. Another one that is missing can mean a drive that is gone, and WSL can leave an empty folder in its place on its own disk. `missing_drive` tells that from a drive that is there, because a drive has a device number of its own.

A folder that the user chooses is checked and made by `backup_folder`, with the script that the installer uses for a Windows drive.

The content files that the copy's rows name go first, to `content/` in the backup folder. A file is copied once. The `backup_file` table knows which files are there, so a backup never lists the folder. A file is deleted when no kept copy of the database can name it, so every kept copy restores in full. A content file that is gone from the data folder is logged, and the backup is made without it.

The daily copies kept are the three newest and one weekly copy. The weekly copy is the earliest copy of the most recent week that has a copy older than those three. With a backup every day it is between three and ten days older than the newest.

## Interface

`ui/` is a pnpm workspace package. It is a single-page app: `src/routes/+layout.ts` turns server rendering off, and the static adapter writes a fallback page for every path. The helper has no Node server, so nothing renders on a server. A path under `/_app/` with no file answers 404, because a browser can't use the page as a script or a stylesheet. [Interface](interface.md) describes its parts.

`ui/src/lib/generated/api.ts` is made from the Rust types. See [API](api.md#types).

## Lints

`Cargo.toml` at the root sets the lints for every crate: no `unsafe` code, no `unwrap`, no `dbg!` and no `todo!`. Tests may use `unwrap`. ESLint limits file length, complexity, nesting depth and parameters in the interface.
