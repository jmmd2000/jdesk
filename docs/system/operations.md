---
title: Operations
tags: [ai_made, jdesk, docs]
---

# Operations

## Local set-up

You need Rust 1.97, Node 26 and pnpm 11. `rust-toolchain.toml` names the exact Rust, and `desktop/rust-toolchain.toml` the one for the window. rustup fetches them by itself.

```bash
pnpm install
```

`pnpm install` also installs the commit hooks, and fetches the [adapters](agents.md#adapters) for Claude and Codex, which take about 100 MB. The agents themselves are [yours to install](agents.md#the-users-own-programs).

## Running the helper

The helper needs `JDESK_INSTANCE`. See [Config](config.md).

```bash
JDESK_INSTANCE=dev JDESK_INTERFACE="$PWD/ui/build" JDESK_ADAPTERS="$PWD/adapters" cargo run -p jdesk -- serve
```

`pnpm build` makes `ui/build`. A new build shows after a reload of the page, with no restart of the helper.

In a second terminal:

```bash
JDESK_INSTANCE=dev cargo run -p jdesk -- status
```

To sign a browser in, print a start address and open it:

```bash
JDESK_INSTANCE=dev cargo run -p jdesk -- open
```

It works once, within 5 minutes. The installed copy's command is `JDESK_INSTANCE=daily jdesk open`.

`status` prints the address, the size of the database and its tables, the backups and the logs, the free space, the last backup and check, `node` and the agents with their paths and versions, the adapters with theirs and the version of the agent each was tested with, the chats that are awake and whether each is working, and any warnings, such as why alerts can't be sent. It needs a running helper.

The automatic starts section counts launches and launch attempts in the last hour of the running helper. It lists the reasons for each agent. When an agent reaches 20, further automatic starts wait for earlier ones to age out. The log records the reasons once an hour while the limit is reached. Send and explicit checks can still start the agent.

In WSL, the free space is that of the Windows drive that holds WSL's disk file. WSL itself doesn't know it, so `status` asks Windows, which takes about a second. The line is left out when Windows can't tell. Under 20 GB there is a warning.

When the backup folder is on a Windows drive, `status` also reads the folder's permissions and warns if another account can open it.

For the installed copy, use `JDESK_INSTANCE=daily jdesk status`.

[Logs](logs.md) says what jdesk writes down, how to read it, and how to make a report.

## Installing

Two ways lead to the same installer, `jdesk install`:

- **From a release:** [the window](window.md#setup) does it by itself, and [Installing](../installing.md#without-the-window) has the steps for a terminal. The archive holds the program, the interface, the list of the adapters and the script `install`. The script checks Node and systemd, and that WSL can start Windows programs. It then fetches the adapters from npm and starts the installer. pnpm checks each package against its checksum in the list. The packages are fetched into a folder in `~/.cache`, which is deleted at the end. When the installed adapters have the same list, the script uses those and fetches nothing.
- **From the repo:** `make install` builds everything first. Run it in a WSL terminal, as a normal user:

```bash
make install BACKUP='X:\jdesk backup'
```

`BACKUP`, or `--backup` for a release, is a full Windows path to a folder that is new, empty or holds only jdesk's own backups. Put it on another physical disk from the one that holds WSL, and put that disk's drive letter in place of `X`. Two drive letters can be on one disk. The install warns when it can tell that the folder and WSL share a disk, and carries on. It sets the folder on the [Settings](interface.md#settings) page, which can change it later. A later install without one keeps the folder already set. With none ever set, the backups stay inside the data folder.

The installer prints what it changes before it starts. When there is a database, it then copies it to `backups/before-change/` in the data folder. After a program that did not start it makes no new copy, so the one from before that program stays.

The install refuses while a chat is working, because it restarts the helper and that ends every agent. `jdesk status` shows which chats work.

To install the [window](#the-window) too, add `WINDOW=yes`. Its installer starts at the end.

An install changes nothing in Windows, unless a backup folder on a Windows drive is named, or an older install set up the task.

### Running in the background

WSL stops a distro 15 seconds after its last session, whatever services run in it. The [window](window.md) and a terminal each hold a session. "Keep jdesk running in the background" on the Settings page has a Windows task hold one from sign-in on. It is off after a new install. From a terminal:

```bash
~/.local/bin/jdesk background on
```

- **The switch** shows whether Windows has the task. When the task opens no session, the page gives the last error in the task's log. Turning it on takes up to 30 seconds.
- **`jdesk background off`** and the switch take the task away. The helper keeps running, and WSL stops with it once no window and no terminal is open.
- **The name of the distro** may hold only letters, digits, `.`, `_` and `-`, because `wsl.exe` takes no quotes around it in the task's command. With another name there is no task.

### The backup folder

The Settings page turns the daily backup on and off, changes its folder and makes a backup at once.

- **The folder** can be a Linux path or a Windows one, such as `D:\jdesk backup`. It has to be new, empty or hold only jdesk's own backups. It can't be inside the data folder. The page says why a folder is refused.
- **On a Windows drive** only your own Windows account can open the folder from then on. The page and `jdesk status` say when another account can. Choosing the same folder again closes it.
- **After a change** the next backup goes to the new folder in full. It is made within the hour, or at once with "Back up now". The old folder stays as it is, and its copies are no longer cleaned up.
- **A drive that is gone** gets no backup, and nothing is written in another place. The page and `jdesk status` say so. The next backup after the drive is back goes there again.
- **With the daily backup off** the copies that exist stay. The copy before an upgrade or a rebuild is still made, inside the data folder.

### Changes to the PC

| Change                                                                                                                                                         | How `jdesk uninstall` reverses it                                                        |
| -------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------- |
| The program at `~/.local/bin/jdesk`, with the one it replaced beside it as `jdesk.previous`                                                                    | Deletes both                                                                             |
| The interface in `~/.local/lib/jdesk/interface`, with the one it replaced beside it as `interface.previous`                                                    | Deletes both                                                                             |
| The adapters in `~/.local/lib/jdesk/adapters`, with the ones they replaced beside them as `adapters.previous`. Each copy takes about 100 MB                    | Deletes both                                                                             |
| The unit `~/.config/systemd/user/jdesk.service`                                                                                                                | Stops the service and deletes the unit                                                   |
| `JDESK_BACKUP` taken out of `~/.config/jdesk/service.env`, when `BACKUP` is given and an older install wrote it                                                | Removes the line of an older install, and the file if nothing else is in it              |
| Linger, which starts the user's services when WSL starts. It does not keep WSL running                                                                         | Turns it off, if the install turned it on and nothing else would stop with it. See below |
| With the background on: the Windows task `jdesk helper`, with its script and log in `%LOCALAPPDATA%\jdesk`                                                     | Stops and removes the task and those files                                               |
| With an alert on: the app `dev.jdesk.helper` under `HKCU\Software\Classes\AppUserModelId`, with its icon in `%LOCALAPPDATA%\jdesk`, for the name on the alerts | Deletes both                                                                             |
| The backup folder, which only the owner's Windows account can open                                                                                             | Leaves it, with the backups                                                              |
| The installer's record and scripts in `~/.local/lib/jdesk`                                                                                                     | Deletes them last                                                                        |

An older install set `vmIdleTimeout=-1` in the Windows user's `.wslconfig`. An update and an uninstall take that edit back and keep later edits. The copy from before it, `.wslconfig.before-jdesk`, goes too, unless the file has other edits since. Such an install always had the task, so the background stays on after an update.

An older install wrote `JDESK_BACKUP` for the service, and the Settings page can't change the folder while it is there. `make install BACKUP=…` takes it out and sets the folder on the page. When the new helper doesn't start, the line is put back for the previous program.

Without linger, WSL starts the user's systemd itself, once, when the distro starts. That can fail, and then no service of the user runs until WSL is started again. When linger can't be turned on, the install warns and goes on. When the user's systemd doesn't run at all, `jdesk open` and the install say so.

In WSL a user is often not logged in as far as systemd knows, and only linger keeps their systemd up. Turning linger off then stops every service and scope of that user, not only jdesk's. So the uninstall leaves it on while others run, names them and prints the command that turns it off.

`make uninstall` runs `jdesk uninstall` from the repo. For a release, run `~/.local/bin/jdesk uninstall`.

The data in `~/.local/share/jdesk` stays after an uninstall. The window has an uninstaller of its own, in Windows.

An install or uninstall that stops half way can be run again.

### The window

The [window](window.md) is a Windows program with an installer, `jdesk-window-x64-setup.exe` in a release. To build it you need these in Windows:

- Rust 1.94 or newer, with the C++ tools of Visual Studio and the Windows SDK.
- Tauri's command line: `cargo install tauri-cli --version 2.13.0 --locked`.

```bash
make install WINDOW=yes
```

This builds the installer after the helper is in place, and starts it. `pnpm build:window` only builds it and prints where it is. It also builds the archive for WSL, which goes into the installer. The build copies `desktop/` and `package.json` to `%LOCALAPPDATA%\jdesk-window-build` and works there. On its first run, Tauri downloads the installer maker NSIS to `%LOCALAPPDATA%\tauri`.

- The installer is for the current Windows user, and needs no administrator.
- It is not signed. Windows SmartScreen can warn that the publisher is unknown. "More info" then "Run anyway" starts it. Smart App Control, when it is on, blocks it with no way past.
- It puts the program in `%LOCALAPPDATA%\jdesk` and an entry in the Start menu, and adds the program to the user's list of installed apps. It registers `jdesk:` links for the user, which a click on an [alert](alerts.md) uses. When Windows has no WebView2, it downloads it.
- A newer installer replaces the program. The window then [updates the helper](window.md#setup).

To remove the window, open Settings in Windows, then Apps, then Installed apps, and uninstall jdesk. Its uninstaller asks whether to delete the window's data too, which is its sign-in, size and place. It asks whether to [remove jdesk from WSL](window.md#uninstall) too. `make uninstall` leaves the window alone and says this.

### Going back

If the new helper does not answer within 60 seconds, the install fails and prints the command that puts the previous program back, with its interface and adapters:

```bash
mv ~/.local/bin/jdesk.previous ~/.local/bin/jdesk \
  && rm -r ~/.local/lib/jdesk/interface \
  && mv ~/.local/lib/jdesk/interface.previous ~/.local/lib/jdesk/interface \
  && rm -r ~/.local/lib/jdesk/adapters \
  && mv ~/.local/lib/jdesk/adapters.previous ~/.local/lib/jdesk/adapters \
  && systemctl --user restart jdesk.service
```

An older version kept its own copies of Claude Code and Codex with the adapters. An update from it deletes `adapters.previous` once the new helper runs, which frees about 700 MB. The previous program then has no adapters to go back to.

The previous program is always one that has worked. A retry after a failed start keeps the same one, and a first install that fails has none. If the previous program says the database is from a newer version, put an older copy back.

### Restoring a copy of the database

SQLite keeps two files beside the database, `jdesk.sqlite-wal` and `jdesk.sqlite-shm`. They belong to the old database and can damage the copy, so they move away with it.

```bash
systemctl --user stop jdesk.service
cd ~/.local/share/jdesk
mkdir replaced
mv jdesk.sqlite* replaced/
cp backups/before-change/<newest copy>.sqlite jdesk.sqlite
systemctl --user start jdesk.service
```

For a daily copy, name a file in the backup folder instead, and bring back the content files that are gone from the data folder:

```bash
cp -rn "<backup folder>/content/." ~/.local/share/jdesk/content/
```

A backup and a restore were timed with a made-up record, on one disk: a database of 1.1 GB and 2.9 GB of content in 20,000 files.

| Step                                                    | Time       |
| ------------------------------------------------------- | ---------- |
| The first backup, which copies every file               | 172 s      |
| The next one, which copies the database and no new file | 30 to 42 s |
| A restore of the oldest copy with its content           | 67 s       |

A backup folder on a Windows drive was not timed. To time it again: `cargo test --release -p jdesk-store large_record -- --ignored --nocapture`. It writes about 10 GB, and also checks every file that the oldest copy names after a deletion.

Delete `replaced` once the helper works. An open page loads everything again by itself, because the helper has a new `run_id`.

### Stopping and starting

| To do this                                             | Run                                                            |
| ------------------------------------------------------ | -------------------------------------------------------------- |
| Restart the helper                                     | `systemctl --user restart jdesk.service`                       |
| Read why the helper would not start                    | `journalctl --user -u jdesk.service -n 50`                     |
| Start the helper and get an address                    | `JDESK_INSTANCE=daily jdesk open`                              |
| Start the task from PowerShell                         | `Start-ScheduledTask -TaskName 'jdesk helper'`                 |
| Stop the task from starting WSL again                  | `Stop-ScheduledTask -TaskName 'jdesk helper'`                  |
| Read when the task started WSL, and why a start failed | `Get-Content "$env:LOCALAPPDATA\jdesk\start-wsl.log" -Tail 20` |

The log holds each start and stop, and what `wsl.exe` and `jdesk hold` printed. At 1 MB the task deletes it and starts a new one.

The last three are for when the background is on. The task starts WSL again 10 seconds after `wsl --shutdown`. Stop the task first when WSL must stay down.

### Agents

Each chat that is awake has its agent in a systemd scope. List them, with the processes in each:

```bash
systemctl --user list-units 'jdesk-daily-*.scope'
systemctl --user status 'jdesk-daily-*.scope'
```

The helper ends them all when it stops, and at a start it ends any that a crash left. A turn that ran is then marked as cut short, and the next prompt wakes the chat.

The log has a line for each agent that did not end by itself and was killed with SIGKILL, with the chat and the time. It is about the agent's own process, and not about the servers it had started.

A chat's raw lines are in `~/.local/share/jdesk/trace/<chat>/`. The file of a chat that sleeps is compressed:

```bash
zstdcat ~/.local/share/jdesk/trace/<chat>/<segment>.jsonl.zst
```

### Rebuilding a chat

A chat's rows can be made again from its trace, for when a line of the agent was once read wrong:

```bash
JDESK_INSTANCE=daily jdesk rebuild <chat>
```

`<chat>` is the ID that names the chat's folder in `trace/`. The helper has to run. An idle chat goes to sleep first, and one that works is refused.

- The trace goes through the same translation and the same rules as the live chat did. The new rows then take the place of the old turns, messages, tool calls, subagents, approvals, questions and usage, all or none.
- The database is copied to `backups/before-change/` first.
- What the user chose stays: the title they typed, the project, the mode, the model and the effort, the queue, the summaries, the trusted folders and the artefacts. The text and the files of a prompt come from its old message.
- A chat is refused when lines of its trace are gone, or when a part of it came from outside.
- A turn that a crash of the helper cut short may get another end time, because the trace does not have it.

## Making a release

```mermaid
flowchart LR
  tag["A tag v1.2.3"] --> checks[The checks of CI]
  tag --> notes[The tag, package.json and the changelog agree]
  checks --> linux[The archive for Linux]
  linux --> window[The installer of the window, with the archive in it]
  notes --> linux
  window --> draft[A draft release]
  draft --> publish[Published by hand]
```

1. Set the version in `package.json`, and change `## [Unreleased]` in `CHANGELOG.md` to `## [1.2.3] - 2027-01-31`, with the day of the release. Commit both as `chore: release 1.2.3`. The version is nowhere else.
2. Run `scripts/release-notes v1.2.3`. It prints the text of the release, or says what does not agree.
3. Push the commit, then tag it `v1.2.3` and push the tag. `.github/workflows/release.yml` does the rest.
4. Look at the draft on GitHub, try its files, and publish it. The addresses in the README lead to the latest published release.

`pnpm build:release` makes the archive with its checksum in `build/release`. A program runs only where the libc is as new as the one it was built with. So the workflow builds it in a container of Ubuntu 22.04, with libc 2.35, and the script fails when the program needs a newer one.

To make the archive on another Linux, run the steps of the job `linux` in that container.

### Third-party notices

The archive and the installer of the window each carry `THIRD-PARTY-NOTICES.txt`, with the licences of the libraries in them, and `RUST-LIBRARY-NOTICES.html`, which Rust ships for its standard library. The installer puts both beside the window's program. `scripts/writeNotices.mjs` makes them in each build, and they are not in git.

- **Crates:** cargo-about 0.9.3 lists those of the target, without the ones that only a build or a test uses. `cargo install` puts it in `build/tools`. `packaging/notices/about.toml` has the licences that are accepted.
- **Packages in the interface:** Vite lists those that are in the built files, the fonts among them.
- **The rest:** `packaging/notices/helper` and `packaging/notices/window` have a text for each thing that no list has: the icons of the agents, SQLite and Microsoft's WebView2 loader. `packaging/notices/crates` has the texts that some crates leave out.

The build stops when a library has no licence text, or a licence that is not accepted. Read that licence before you add it to the list. The release also stops when the archive or the installer lacks the notices.

## Updating an adapter

```bash
scripts/update-adapter claude 1.2.3
```

This pins the Claude adapter at that version in the repo, installs it and runs [the tests against the real Claude](#the-real-claude) with it, which use the plan.

- When a test fails, the old version is put back.
- When all pass, commit `adapters/package.json` and `pnpm-lock.yaml`. The next install then gives the new version to the daily copy, and keeps the one before it.
- `scripts/update-adapter back` puts back the version from before the last update.
- pnpm takes no version that is less than a day old.
- The Codex adapter can't be updated this way yet, because no test runs the real Codex.

## Developing the interface

`pnpm dev` serves the interface on port 48601 and shows each change at once. It passes `/start`, `/api` and `/content` on to a helper. Sign in at its own address, `http://localhost:48601`, with the token of that helper.

### With made-up chats

The [fake helper](interface.md#fake-helper) has made-up chats in every state. Start each in its own terminal:

```bash
pnpm fake-helper
```

```bash
pnpm dev
```

Then open `http://localhost:48601/start?token=fake`.

### With a running helper

Name the helper in `JDESK_HELPER`:

```bash
JDESK_HELPER=http://127.0.0.1:4821 pnpm dev
```

Then print a start address, and open it with `localhost:48601` in place of the helper's `127.0.0.1:4821`:

```bash
JDESK_INSTANCE=dev cargo run -p jdesk -- open
```

The helper answers only on its own address. The development server gives each request that address as its `Host`. It changes the `Origin` only of its own pages, so the helper still turns away a page from anywhere else.

An HTML artefact stays empty there, because its policy lets only the helper's own address show it in a frame. Use "Open in tab", or the helper's own address.

### With the fake agent

`pnpm test-helper` builds and starts a real helper whose agent is the fake one, on free ports and in a temporary folder. It needs a built interface, from `pnpm build`. It prints its address, a start address, a folder for a new chat and the prompts that the agent knows. Ctrl+C stops it and removes the folder.

## Commands

Run these from the repo root. `make <name>` runs the same command. `make install` and `make uninstall` have no `pnpm` form.

| Command                 | What it runs                                                                     |
| ----------------------- | -------------------------------------------------------------------------------- |
| `pnpm build`            | `cargo build --release` for the workspace, then the interface's build            |
| `pnpm build:adapters`   | Copies the pinned adapters into `build/adapters`, for the installer              |
| `pnpm build:release`    | Builds the archive of a release, on Ubuntu 22.04                                 |
| `pnpm build:window`     | Builds the installer of the window, with the Rust of Windows                     |
| `pnpm dev`              | Vite's development server for the interface, on port 48601                       |
| `pnpm fake-helper`      | The fake helper, on port 48610                                                   |
| `pnpm test-helper`      | A real helper with the fake agent, in a temporary folder                         |
| `pnpm lint`             | Clippy with warnings as errors, then ESLint                                      |
| `pnpm lint:window`      | Clippy on the window's crate, with the Rust of Windows                           |
| `pnpm format`           | rustfmt, then Prettier, then ESLint's fixes                                      |
| `pnpm format:check`     | The same three, changing nothing                                                 |
| `pnpm types`            | Writes the interface's API types from the Rust types                             |
| `pnpm typecheck`        | `cargo check`, a check that the API types are up to date, then `svelte-check`    |
| `pnpm test:unit`        | The tests beside the code                                                        |
| `pnpm test:integration` | The tests that run the helper as a process                                       |
| `pnpm test:e2e`         | Playwright's tests of the built interface, with the fake helper and the real one |
| `pnpm test`             | Every tier but the window's                                                      |
| `pnpm test:window`      | The unit tests of the window's crate, with the Rust of Windows                   |
| `pnpm test:claude`      | The tests against the real Claude. They use its plan                             |
| `pnpm deadcode`         | knip, which lists unused files, exports and packages                             |

## Commit hooks

Husky runs two hooks.

`pre-commit` runs these in order and stops at the first failure:

1. `scan-staged-secrets`, if it is installed. It looks for keys and tokens in the staged changes.
2. `scripts/check-private-names`. See below.
3. lint-staged: Prettier, ESLint's fixes and rustfmt on the staged files. If one changes a file, the commit stops so the fix can be staged.
4. Clippy, the type checks and the unit tests.

`commit-msg` runs `check-commit-message`, if it is installed. It checks the subject's type and length.

## Private names check

The repo is public, and its test data is made up. `scripts/check-private-names` stops a commit when a staged line holds a name from a list kept outside the repo: a real user name, host, path or project name.

The list is a text file with one name per line, and `#` starts a comment. Point the repo at it once:

```bash
git config jdesk.privateNames /path/to/private-names.txt
```

With no list set, the check prints a line and lets the commit through.

## Tests

Three tiers run with `pnpm test`, and a fourth only by hand. `.github/workflows/ci.yml` runs the three on GitHub, with the format, lint, type and audit checks, for each push to `main` and each pull request. A second job on Windows lints, tests and builds the window.

- **Unit tests** sit beside the code, in Rust and in the interface, and run in the commit hook. One of them starts a systemd scope of its own. The backup keep rule and the three paged reads also have property tests, which check them against made-up dates and rows.
- **Integration tests** are in `crates/jdesk/tests`. Each starts `jdesk serve` as a process on a data folder in a temporary place and on any free port, then stops it. The API tests write their rows through `helper.sock`, which only a test instance allows. They stay out of the commit hook.
- **Browser tests** are in `ui/tests`. They build the interface and open it in Playwright's Chromium. They stay out of the commit hook. Install the browser once: `pnpm --filter jdesk-ui exec playwright install chromium`. Four run at a time on a PC, and one for each processor on GitHub. To run another number, add `--workers` and the number. There are two projects:
  - `fake-helper` serves the interface from the [fake helper](interface.md#fake-helper). Each test starts one of its own in a thread, so it finds the made-up chats as they are at the start. It opens every kind of chat at 390 pixels, and tests approvals, the sandbox of HTML artefacts and the sign-in. It fails on a page error, a break of the content policy or sideways scroll.
  - `real-helper` is `ui/tests/realHelper`. Each test starts `jdesk serve` as a test instance with the fake agent, on free ports and a temporary data folder. It signs in with `jdesk open`, and fails if a scope or a process is left at its end. Run it alone with `pnpm --filter jdesk-ui exec playwright test --project real-helper`.

- **The window's tests** sit beside its code. They run with `pnpm test:window`, or on Windows with `cargo test --lib` in `desktop/`. They open no window and need no WSL. No hook runs them.
- **Tests against the real Claude** are in `crates/jdesk/tests/real_claude.rs`. See below.

`agents.rs`, `chats.rs` and `waking.rs` run chats against `crates/fake-agent`. The test sets `JDESK_FAKE_AGENT`, and each chat's folder holds a `fake-agent.json` that says what the agent does for each prompt. Each such test starts real systemd scopes, named `jdesk-test-<hash>-...`, and fails if a scope or a process is left at its end. They need a systemd user instance, which WSL has when systemd is on.

`alerts.rs` sets `JDESK_FAKE_POWERSHELL` to a script that writes down each alert, so it shows nothing. The scripts for Windows have no tests of their own.

The installer's tests run it in a scratch home folder. Their `PATH` holds only fake versions of `systemctl`, `loginctl`, `wslpath` and `powershell.exe`, which record how they were called. They run the daily instance, so their data folder is named `jdesk` inside a temporary folder.

`update_adapter.rs` runs `scripts/update-adapter` in a made-up repo, with packages from a small server of its own. It needs `pnpm` on the `PATH`.

Every other test uses a temporary folder whose name ends in `_test`. No test can open the daily or the development data, because the helper refuses a folder that does not fit its instance.

### The real Claude

```bash
pnpm test:claude
```

This runs chats with the Claude Code that is installed, through the adapter in the repo's `adapters` folder. They use the plan that Claude is signed in to. One run sends 10 short prompts to the model `haiku`, one chat at a time.

- They cover a reply with the plan and its meters, an edit with a yes and one with a no, a question, a cancel, a sleep, a session that is gone, a subagent, and what a folder runs before it is trusted.
- They run in one folder, which `JDESK_SCRATCH` names. The helper is a test instance with a temporary data folder. The chats stay in Claude's own store, under that folder.
- Claude loads the user's own settings, hooks and MCP servers there. The text of a failed test can hold some of them, so read it before it goes anywhere.
- To run one, add a part of its name: `pnpm test:claude a_question`.
- No hook runs them, and neither does `pnpm test`.
