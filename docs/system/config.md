---
title: Config
tags: [ai_made, jdesk, docs]
---

# Config

The helper reads its settings from the environment once, when it starts. A missing or wrong value stops it with a message that names the variable. `.env.example` lists them all.

| Variable                | Needed                | Meaning                                                                                                                                                                                                                                                                                         |
| ----------------------- | --------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `JDESK_INSTANCE`        | Always                | Which copy this is: `daily`, `dev` or `test`                                                                                                                                                                                                                                                    |
| `JDESK_DATA`            | For the test instance | The data folder, as an absolute path of 95 characters or fewer                                                                                                                                                                                                                                  |
| `JDESK_BACKUP`          | No                    | Where the daily backup goes. It wins over the folder of the Settings page. With neither, it stays inside the data folder. The folder has to be there                                                                                                                                            |
| `JDESK_PORT`            | No                    | The port on `127.0.0.1`. See the table of instances for the defaults                                                                                                                                                                                                                            |
| `JDESK_ARTEFACT_PORT`   | No                    | The port on `127.0.0.1` that shows the pages agents make. See the table of instances for the defaults                                                                                                                                                                                           |
| `JDESK_INTERFACE`       | No                    | The folder of the built interface, as an absolute path. The daily instance uses `~/.local/lib/jdesk/interface`. The others serve no interface when it is not set                                                                                                                                |
| `JDESK_ADAPTERS`        | No                    | The folder whose `node_modules` holds the adapters of Claude and Codex, as an absolute path. The daily instance uses `~/.local/lib/jdesk/adapters`. The others have neither agent when it is not set                                                                                            |
| `JDESK_SCRATCH`         | No                    | The folder where the tests against a real agent run their chats, as an absolute path. `~/.local/share/jdesk-scratch` when it is not set. The daily instance leaves the chats of that folder out of its chat list, and the development instance lists the chats from outside of that folder only |
| `JDESK_LIVE_LIMIT`      | No                    | The most chats that may have an agent running at once. It wins over the Settings page, which has 3 until it is changed                                                                                                                                                                          |
| `JDESK_IDLE_MINUTES`    | No                    | How long a chat does nothing before its agent is stopped. The next prompt starts it again. A fraction works. It wins over the Settings page, which has 20 until it is changed                                                                                                                   |
| `JDESK_STALL_MINUTES`   | No                    | How long a turn has no news before it is marked as stalled. 5 when it is not set. A fraction works                                                                                                                                                                                              |
| `JDESK_FAKE_AGENT`      | No                    | A program that stands in for every agent, as an absolute path. Only the test instance takes it                                                                                                                                                                                                  |
| `JDESK_FAKE_POWERSHELL` | No                    | A program that stands in for `powershell.exe`, as an absolute path. Only the test instance takes it, and it has none when this is not set                                                                                                                                                       |
| `SHELL`                 | No                    | The login shell to read the environment from. `/bin/sh` when it is not set                                                                                                                                                                                                                      |
| `HOME`                  | For the defaults      | Used to find the default folders                                                                                                                                                                                                                                                                |

`pnpm dev` reads one variable of its own, `JDESK_HELPER`: the address of the helper it talks to, such as `http://127.0.0.1:4821`. The fake helper is used when it is not set. See [Operations](operations.md#with-a-running-helper).

An agent is started without any of these variables. It gets one of its own, `JDESK_ARTEFACTS`, with the path of its chat's [artefacts folder](artefacts.md#the-folder).

## Settings of the installed copy

The service sets `JDESK_INSTANCE=daily` and reads two files. Neither has to exist.

| File                                 | Written by                                                                  | Holds                                                         |
| ------------------------------------ | --------------------------------------------------------------------------- | ------------------------------------------------------------- |
| `~/.config/jdesk/service.env`        | You. The install only takes `JDESK_BACKUP` out                              | Any of the settings above                                     |
| `$XDG_RUNTIME_DIR/jdesk/windows.env` | `jdesk hold` at each start of the Windows task, or `jdesk open` without one | `WSL_DISTRO_NAME` and `PATH`, and `WSL_INTEROP` from the task |

After a change to `service.env`, run `systemctl --user restart jdesk.service`.

## Instances and data folders

Each instance has its own data folder, port and lock, so two can run side by side.

| Instance | Default data folder        | The folder's name must        | Default port | Default port for artefacts |
| -------- | -------------------------- | ----------------------------- | ------------ | -------------------------- |
| `daily`  | `~/.local/share/jdesk`     | Be `jdesk`                    | 4820         | 4830                       |
| `dev`    | `~/.local/share/jdesk_dev` | End in `_dev`                 | 4821         | 4831                       |
| `test`   | None. Set `JDESK_DATA`     | End in `_test` or `_test_e2e` | Any free one | Any free one               |

A port of 0 also takes any free one, for the test instance only. The log and `jdesk status` show the port in use. A browser is signed in to one port, so a new `JDESK_PORT` needs a new sign-in.

The helper refuses a folder whose name does not fit its instance. That stops a test run or a development build from opening the daily data. Only a folder whose name ends in `_dev`, `_test` or `_test_e2e` can be wiped.

`JDESK_INSTANCE` has no default, so a run with no settings can't touch the daily data by mistake.

## What the data folder holds

Only its owner can read the folder.

| Path                     | What it is                                                                                           |
| ------------------------ | ---------------------------------------------------------------------------------------------------- |
| `jdesk.sqlite`           | The database                                                                                         |
| `search.sqlite`          | The index of the search. It is made again at the next start when it is gone                          |
| `content/`               | Large content, in files named by their hash                                                          |
| `artefacts/`             | The files that agents make to be looked at, in a folder for each chat                                |
| `spool/`                 | Long messages still being written, and content files half written                                    |
| `empty/`                 | The working folders of the sessions that belong to no chat. Each is made again for its next session  |
| `trace/`                 | The raw lines of each chat                                                                           |
| `backups/before-change/` | A copy of the database from before each update, migration and rebuild. The last three stay           |
| `backups/daily/`         | The daily copies, when no other folder is set                                                        |
| `logs/helper.log`        | The helper's log, and `helper.log.1` before it. 5 MB each at most                                    |
| `crashes/`               | One small JSON file for each crash                                                                   |
| `environment.json`       | The login shell's last good environment. It can hold secrets                                         |
| `servers.json`           | The user's MCP servers, with their tokens. No backup has it. See [MCP servers](mcp-servers.md)       |
| `windows/`               | The scripts that make a backup folder on a Windows drive. Written again at each change of the folder |
| `sessions.json`          | Hashes of each signed-in browser's cookie and page secret                                            |
| `helper.lock`            | The lock that stops a second helper on the same folder                                               |
| `helper.sock`            | The socket `jdesk status` and `jdesk open` talk to                                                   |
