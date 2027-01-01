# Building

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

Add `WINDOW=yes` to build and install the window too. It needs Rust and Tauri's command line in Windows. [Operations](system/operations.md#the-window) has the steps. `make uninstall` reverses the install.

## Stack

- Helper: Rust with Axum and SQLite, a Cargo workspace under `crates/`.
- Interface: SvelteKit with the static adapter, Svelte 5, TypeScript and vanilla CSS, under `ui/`.
- Window: Tauri 2, under `desktop/`.
- Packages: pnpm for the interface and the repo's tools.
- Hooks: Husky with lint-staged, rustfmt, Clippy, Prettier and ESLint.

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

## Releases

jdesk is not deployed anywhere. A tag such as `v1.2.3` has GitHub Actions check it, build it and make a draft release. [Operations](system/operations.md#making-a-release) has the steps.
