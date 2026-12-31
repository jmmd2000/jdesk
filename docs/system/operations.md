---
title: Operations
tags: [ai_made, jdesk, docs]
---

# Operations

## Local set-up

You need Rust 1.97, Node 26 and pnpm 11.

```bash
pnpm install
```

`pnpm install` also installs the commit hooks.

## Running the helper

The helper needs `JDESK_INSTANCE`. See [Config](config.md).

```bash
JDESK_INSTANCE=dev cargo run -p jdesk -- serve
```

In a second terminal:

```bash
JDESK_INSTANCE=dev cargo run -p jdesk -- status
```

`status` prints the size of the database and its tables, the backups and the logs, the free space, the last backup and check, the programs found on the login shell's `PATH`, and any warnings. It needs a running helper.

## Commands

Run these from the repo root. `make <name>` runs the same command.

| Command                 | What it runs                                                           |
| ----------------------- | ---------------------------------------------------------------------- |
| `pnpm build`            | `cargo build --release` for the workspace, then the interface's build  |
| `pnpm lint`             | Clippy with warnings as errors, then ESLint                            |
| `pnpm format`           | rustfmt, then Prettier, then ESLint's fixes                            |
| `pnpm format:check`     | The same three, changing nothing                                       |
| `pnpm typecheck`        | `cargo check` for the workspace, then `svelte-check` for the interface |
| `pnpm test:unit`        | The tests beside the code                                              |
| `pnpm test:integration` | The tests that run the helper as a process                             |
| `pnpm test`             | Both tiers                                                             |
| `pnpm deadcode`         | knip, which lists unused files, exports and packages                   |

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

Two tiers exist.

- **Unit tests** sit beside the code and run in the commit hook. The backup keep rule also has a property test, which checks the rule against made-up sets of dates.
- **Integration tests** are in `crates/jdesk/tests`. Each starts `jdesk serve` as a process on a data folder in a temporary place, then stops it. They stay out of the commit hook.

Every test uses a temporary folder whose name ends in `_test`. No test can open the daily or the development data, because the helper refuses a folder that does not fit its instance.
