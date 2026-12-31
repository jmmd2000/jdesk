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

## Commands

Run these from the repo root. `make <name>` runs the same command.

| Command             | What it runs                                                           |
| ------------------- | ---------------------------------------------------------------------- |
| `pnpm build`        | `cargo build --release` for the workspace, then the interface's build  |
| `pnpm lint`         | Clippy with warnings as errors, then ESLint                            |
| `pnpm format`       | rustfmt, then Prettier, then ESLint's fixes                            |
| `pnpm format:check` | The same three, changing nothing                                       |
| `pnpm typecheck`    | `cargo check` for the workspace, then `svelte-check` for the interface |
| `pnpm test:unit`    | `cargo test` for the workspace                                         |
| `pnpm test`         | Every test tier. Today that is the unit tests                          |
| `pnpm deadcode`     | knip, which lists unused files, exports and packages                   |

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

One tier exists: Rust unit tests beside the code, run by `pnpm test:unit`. No test is written yet, because no logic is.
