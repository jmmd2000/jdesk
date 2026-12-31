# jdesk

jdesk is a desktop app for chatting with Claude Code, Codex and Antigravity from one window. Each agent runs through the Agent Client Protocol (ACP), signed in with its own subscription. It is built for one person on Windows with WSL.

The build has just started. The repo holds the project skeleton and no working app yet.

## Features

None yet.

## Stack

- Helper: Rust, a Cargo workspace under `crates/`.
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

## Commands

Run these from the repo root. `make <name>` runs the same command.

| Command             | Purpose                                                                  |
| ------------------- | ------------------------------------------------------------------------ |
| `pnpm build`        | Builds the helper and the interface                                      |
| `pnpm lint`         | Runs Clippy and ESLint                                                   |
| `pnpm format`       | Formats every file with rustfmt and Prettier, and applies ESLint's fixes |
| `pnpm format:check` | Checks the formatting and runs ESLint, and changes nothing               |
| `pnpm typecheck`    | Checks the Rust and TypeScript types                                     |
| `pnpm test:unit`    | Runs the unit tests                                                      |
| `pnpm test`         | Runs every test tier                                                     |
| `pnpm deadcode`     | Lists unused files, exports and packages in the interface                |

## Deployment

jdesk is not deployed anywhere. It runs on the PC it is built on.

## Docs

- [System docs](docs/system/index.md): how it works, for people and agents.
