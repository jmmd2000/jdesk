# jdesk

jdesk is a desktop app for chatting with Claude Code, Codex and Antigravity from one window. Each agent runs through the Agent Client Protocol (ACP), signed in with its own subscription. It is built for one person on Windows with WSL.

The build is under way. The helper starts with Windows, looks after its own database, serves an API and runs chats with Claude Code. Codex and Antigravity can be started too, and are not tested against the real programs yet.

## Features

- **Private address:** the interface opens only on this PC, after a sign-in with a one-time address from `jdesk open`.
- **Trusted folders:** a folder's hooks and MCP servers run only after a yes to the exact list.
- **Artefacts:** each version of a file that an agent makes to be looked at is kept, and an HTML one is shown with no network.
- **Projects:** chats are grouped by the git repo they work in.
- **Backups:** the helper copies its database and its content files once a day, and the database before every change to its layout.
- **Starts at sign-in:** a Windows task starts WSL and the helper, with no terminal open.
- **Rebuild:** `jdesk rebuild` makes a chat's record again from the raw lines that its agent sent.
- **Status:** `jdesk status` prints sizes, free space, the last backup, the chats that are awake and anything that needs attention.

## Stack

- Helper: Rust with Axum and SQLite, a Cargo workspace under `crates/`.
- Interface: SvelteKit with the static adapter, Svelte 5, TypeScript and vanilla CSS, under `ui/`.
- Packages: pnpm for the interface and the repo's tools.
- Hooks: Husky with lint-staged, rustfmt, Clippy, Prettier and ESLint.

## Getting started

You need Rust 1.97, Node 26 and pnpm 11.

```bash
pnpm install
```

```bash
pnpm build
```

## Installing

`make install` builds jdesk and installs the daily copy. It adds a user service, a Windows task and one WSL setting. Run it in a WSL terminal, and name a backup folder on another physical disk from the one that holds WSL. Put that disk's drive letter in place of `X`:

```bash
make install BACKUP='X:\jdesk backup'
```

`make uninstall` reverses it and keeps the data. [Operations](docs/system/operations.md#installing) lists every change to the PC.

## Opening

Print a start address, then open it in a browser on the same PC:

```bash
JDESK_INSTANCE=daily jdesk open
```

## Commands

Run these from the repo root. `make <name>` runs the same command. `make install` and `make uninstall` have no `pnpm` form.

| Command                 | Purpose                                                                  |
| ----------------------- | ------------------------------------------------------------------------ |
| `pnpm build`            | Builds the helper and the interface                                      |
| `pnpm build:adapters`   | Copies the pinned adapters for the installer                             |
| `pnpm lint`             | Runs Clippy and ESLint                                                   |
| `pnpm format`           | Formats every file with rustfmt and Prettier, and applies ESLint's fixes |
| `pnpm format:check`     | Checks the formatting and runs ESLint, and changes nothing               |
| `pnpm types`            | Writes the interface's API types from the Rust types                     |
| `pnpm typecheck`        | Checks the Rust and TypeScript types                                     |
| `pnpm test:unit`        | Runs the unit tests                                                      |
| `pnpm test:integration` | Runs the tests that start the helper as a process                        |
| `pnpm test`             | Runs every test tier                                                     |
| `pnpm test:claude`      | Runs the tests against the real Claude, which use its plan               |
| `pnpm deadcode`         | Lists unused files, exports and packages in the interface                |

## Deployment

jdesk is not deployed anywhere. `make install` installs it on the PC it is built on.

## Docs

- [System docs](docs/system/index.md): how it works, for people and agents.
