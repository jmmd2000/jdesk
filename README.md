# jdesk

jdesk is a desktop app for chatting with Claude Code, Codex and Antigravity from one window. Each agent runs through the Agent Client Protocol (ACP), signed in with its own subscription. It is built for one person on Windows with WSL.

What has not been tried on a PC yet is under [In progress](#in-progress).

## Features

- **Chats:** messages, a message into the turn that runs or after it, approvals, questions and a way to stop a turn, in Claude Code, Codex and Antigravity.
- **Message box:** one picker for every agent's models, effort levels, slash commands, images, files and `@` file names.
- **Diagrams:** a Mermaid block in a reply is drawn, and a Markdown block is shown as a document.
- **Subagents:** a map of who started whom, with each one's time, its prompt, its work and its answer.
- **Handover:** a chat continues in another agent, after a look at the exact text that goes out, with secrets hidden.
- **Summaries:** a small model sums up a chat from its record, and the next chat starts with one summary of the whole project.
- **Search:** chats by title, messages by text and artefacts by name, with each message opened at its place.
- **Set-up check:** the instructions, skills and MCP servers of each agent, side by side.
- **Chats from outside:** what was started in a terminal is in the list and in the search, can be read as it grows, and goes on in the same session or in a copy.
- **Usage:** how much of each plan's limits is gone, and when they reset.
- **Desk:** every chat in one table, with the ones that wait for an answer first.
- **Archive:** a chat is kept until it is archived or deleted by hand.
- **Private address:** the interface opens only on this PC, after a sign-in with a one-time address from `jdesk open`.
- **Alerts:** a Windows alert when a chat needs an answer, finishes, fails or stalls, unless it is on screen. They are off until you turn them on.
- **Background:** one switch keeps jdesk running with no window open, from the Windows sign-in on. It is off until you turn it on.
- **Awake:** the PC doesn't go to sleep by itself while a chat works.
- **Window:** a Windows program that puts the helper in WSL, keeps it up to date, signs in and shows jdesk in a window of its own, with the number of chats that wait on its taskbar icon.
- **MCP servers:** one list with those of every agent. A server that you have in one agent, or add in jdesk, can be used in all of them. No agent's own config is changed. A panel shows the servers of a chat, how often it has called each tool and in which turns. A server can have an image of your own.
- **Settings:** the model, effort level and mode that new chats start with, the theme, the text size and other looks, and when a chat sleeps.
- **Trusted folders:** a folder's hooks and MCP servers run only after a yes to the exact list.
- **Artefacts:** each version of a file that an agent makes to be looked at is kept, and an HTML one is shown with no network.
- **Projects:** chats are grouped by the git repo they work in.
- **Backups:** the helper copies its database and its content files once a day, to a folder you choose, and the database before every change to its layout. The daily copy can be turned off.
- **Rebuild:** `jdesk rebuild` makes a chat's record again from the raw lines that its agent sent.
- **Status:** `jdesk status` prints sizes, free space, the last backup, the chats that are awake and anything that needs attention.
- **Report:** the versions, the settings and the logs in one text, to save for someone who looks into a problem. It names no chat and no folder.
- **No telemetry:** jdesk itself sends nothing about you or your PC anywhere. Your agents talk to their own makers.

## In progress

- **Background:** with the switch on, a Windows task starts WSL and the helper at sign-in, with no terminal open. It has not been tried through a restart of Windows yet.
- **One installer:** its parts are tested, and it has not been run as a whole on a PC yet.

## Stack

- Helper: Rust with Axum and SQLite, a Cargo workspace under `crates/`.
- Interface: SvelteKit with the static adapter, Svelte 5, TypeScript and vanilla CSS, under `ui/`.
- Window: Tauri 2, under `desktop/`.
- Packages: pnpm for the interface and the repo's tools.
- Hooks: Husky with lint-staged, rustfmt, Clippy, Prettier and ESLint.

## Installing

You need:

- Windows 11 on an x64 PC, with WSL 2 and [systemd turned on](https://learn.microsoft.com/windows/wsl/systemd) in it. The Linux in WSL has to be as new as Ubuntu 22.04.
- Node 22.13 or newer, inside WSL.
- At least one of Claude Code, Codex and Antigravity, inside WSL and signed in. jdesk runs the one that you installed. [Getting started](docs/getting-started.md#requirements) has the links.
- About 600 MB of free disk space, for an install and for each update.

Download `jdesk-window-x64-setup.exe` from the [latest release](https://github.com/jmmd2000/jdesk/releases/latest) and run it. jdesk then opens, puts its helper in WSL and shows each step.

- **The warning:** the installer is not signed, so Windows warns about it. The browser may say that the file isn't commonly downloaded: choose to keep it. At "Windows protected your PC", click "More info", then "Run anyway". When Smart App Control is on, Windows blocks the installer with no way past it. Use [jdesk in a browser](#without-the-window) then.
- **In WSL** it adds the program, a user service, and linger, which starts your services when WSL starts. It fetches the adapters of Claude and Codex from npm, about 30 MB. [Operations](docs/system/operations.md#changes-to-the-pc) lists every change.
- **When something is missing,** such as Node, the page says what to do. "Try again" goes on from there.
- **Backups** stay on the same disk as the chats until you choose a folder on the Settings page. Choose one on another physical disk.
- **With no window open** WSL stops after a while, and the chats with it. For chats that go on, turn on "Keep jdesk running in the background" on the Settings page.

### Updating

Run the newer `jdesk-window-x64-setup.exe`. When Windows asks whether to uninstall the old version first, either answer works. jdesk then updates the helper too. The chats stay, and the database is copied before anything else changes. While a chat is working the update waits, and you can open jdesk without it.

### Uninstalling

In Windows, open Settings, Apps, Installed apps, and uninstall jdesk. It asks whether to remove jdesk from WSL too. The chats and the backups stay in either case.

### Without the window

For jdesk in a browser only, install the helper from a WSL terminal:

```bash
cd "$(mktemp -d)"
curl -fL --remote-name-all https://github.com/jmmd2000/jdesk/releases/latest/download/jdesk-linux-x64.tar.gz{,.sha256}
sha256sum -c jdesk-linux-x64.tar.gz.sha256 && tar -xzf jdesk-linux-x64.tar.gz
```

```bash
jdesk/install --backup 'X:\jdesk backup'
```

`X:\jdesk backup` is a folder on another physical disk from the one that holds WSL. You can leave `--backup` out and choose a folder later. The same steps with a newer release update it. To remove it:

```bash
~/.local/bin/jdesk uninstall
```

## Opening

Open jdesk from the Start menu. Without the window, print a start address, then open it in a browser on the same PC:

```bash
JDESK_INSTANCE=daily ~/.local/bin/jdesk open
```

## Building

You need Rust 1.97, Node 26 and pnpm 11.

```bash
pnpm install
```

```bash
pnpm build
```

To use the interface with the real helper and a fake agent, run `pnpm test-helper` and open the start address it prints. To look at it with made-up chats, run `pnpm fake-helper` in one terminal and `pnpm dev` in another, then open `http://localhost:48601/start?token=fake`.

`make install` builds the helper and installs it, with the same installer as a release:

```bash
make install BACKUP='X:\jdesk backup'
```

Add `WINDOW=yes` to build and install the window too. It needs Rust and Tauri's command line in Windows. [Operations](docs/system/operations.md#the-window) has the steps. `make uninstall` reverses the install.

## Commands

Run these from the repo root. `make <name>` runs the same command. `make install` and `make uninstall` have no `pnpm` form.

| Command                 | Purpose                                                                  |
| ----------------------- | ------------------------------------------------------------------------ |
| `pnpm build`            | Builds the helper and the interface                                      |
| `pnpm build:release`    | Builds the archive of a release, on Ubuntu 22.04                         |
| `pnpm build:window`     | Builds the installer of the Windows window                               |
| `pnpm dev`              | Starts the interface's development server                                |
| `pnpm fake-helper`      | Starts a stand-in for the helper with made-up chats                      |
| `pnpm build:adapters`   | Copies the pinned adapters for the installer                             |
| `pnpm lint`             | Runs Clippy and ESLint                                                   |
| `pnpm format`           | Formats every file with rustfmt and Prettier, and applies ESLint's fixes |
| `pnpm format:check`     | Checks the formatting and runs ESLint, and changes nothing               |
| `pnpm types`            | Writes the interface's API types from the Rust types                     |
| `pnpm typecheck`        | Checks the Rust and TypeScript types                                     |
| `pnpm test:unit`        | Runs the unit tests                                                      |
| `pnpm test:integration` | Runs the tests that start the helper as a process                        |
| `pnpm test:e2e`         | Runs the smoke test of the interface in a browser                        |
| `pnpm test`             | Runs every test tier                                                     |
| `pnpm lint:window`      | Lints the Windows window                                                 |
| `pnpm test:window`      | Tests the Windows window                                                 |
| `pnpm test:claude`      | Runs the tests against the real Claude, which use its plan               |
| `pnpm deadcode`         | Lists unused files, exports and packages in the interface                |

## Deployment

jdesk is not deployed anywhere. A tag such as `v1.2.3` has GitHub Actions check it, build it and make a draft release. [Operations](docs/system/operations.md#making-a-release) has the steps.

## Third-party licences

Each release has the licences of the libraries in it, in `THIRD-PARTY-NOTICES.txt`.

## Docs

- [Changelog](CHANGELOG.md): what each release adds and changes.
- [Getting started](docs/getting-started.md): trying jdesk, and sharing skills, instructions and MCP servers between the agents. You can give it to an agent.
- [System docs](docs/system/index.md): how it works, for people and agents.
