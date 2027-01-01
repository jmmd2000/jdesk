# <img src="ui/static/icon.svg" width="28" alt=""> jdesk

Claude Code, Codex and Antigravity in one desktop app, on Windows with WSL. Each agent runs on your own subscription.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/chat-dark.webp">
  <img src="docs/images/chat-light.webp" alt="A chat in which Claude Code asked Codex and Antigravity the same question, with a map of the three subagents">
</picture>

## Features

- **Switch agents mid-chat.** Hit a limit in Claude Code and carry on in Codex. You see the text that goes over before it is sent.
- **Ask several at once.** An agent can start subagents in the other two, and a map shows what each one is doing.
- **Find what needs you.** The Desk lists every chat that waits for an answer, and Windows can alert you.
- **Keep an eye on limits.** See how much of each plan is used and when it resets.
- **Bring your terminal chats.** Chats started in a terminal are in the list too, and you can continue them.
- **Share MCP servers.** Add a server once and use it in every agent.
- **Keep what they make.** Web pages, diagrams and documents open beside the chat, with every version saved.

jdesk keeps your chats on your PC and backs them up every day. It has no telemetry.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/approval-dark.webp">
  <img src="docs/images/approval-light.webp" width="620" alt="A chat that moved from Claude Code to Codex, which asks to run a command">
</picture>

## Installing

You need Windows 11, WSL 2 with systemd, Node 22.13 or newer in WSL, and at least one of the three agents installed there and signed in.

1. Download `jdesk-window-x64-setup.exe` from the [latest release](https://github.com/jmmd2000/jdesk/releases/latest).
2. Run it. The installer is not signed, so Windows shows a warning: click "More info", then "Run anyway".
3. jdesk opens and sets up its part in WSL.

[The full guide](docs/installing.md) covers updates, removal, and using jdesk in a browser without the Windows app.

## Development

The helper is Rust with SQLite, the interface is SvelteKit, and the window is Tauri. To try the interface with made-up chats, install the packages:

```bash
pnpm install
```

Start the stand-in for the helper, and leave it running:

```bash
pnpm fake-helper
```

In a second terminal:

```bash
pnpm dev
```

Then open `http://localhost:48601/start?token=fake`. [Building](docs/building.md) has the full setup, every command and how a release is made.

## Docs

- [Setting up your agents](docs/getting-started.md): sharing skills, instructions and MCP servers between the agents.
- [System docs](docs/system/index.md): how jdesk works.
- [Changelog](CHANGELOG.md)
