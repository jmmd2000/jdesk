# Getting started

How to try jdesk, and how to make the skills, instructions and MCP servers you have now work in every agent. You can follow it yourself or [give it to an agent](#for-an-agent).

jdesk runs the CLIs you already use: Claude Code, Codex and Antigravity. It uses their sign-ins and their settings, and moves nothing. One of the three is enough to start, and one that you install later is found without a restart.

## Installing

To use jdesk, download one file and run it. [The README](../README.md#installing) has the steps. The rest of this page is for building it from the repo, and for sharing what your agents have.

## Requirements

- Windows with WSL 2, with systemd turned on in WSL. `systemctl --user is-system-running` prints `running` when it is.
- Rust 1.97, Node 26 and pnpm 11, inside WSL.
- Several GB of free disk space for the repo, its packages and a build.
- At least one of the CLIs, installed inside WSL and signed in.

| Agent       | Install                                                                     | Sign in                              |
| ----------- | --------------------------------------------------------------------------- | ------------------------------------ |
| Claude Code | [Quickstart](https://code.claude.com/docs/en/quickstart)                    | Run `claude`, or `claude auth login` |
| Codex       | [Codex CLI](https://learn.chatgpt.com/docs/codex/cli)                       | Run `codex`, or `codex login`        |
| Antigravity | [Getting started](https://antigravity.google/docs/getting-started/?tab=cli) | `agy login`                          |

jdesk never starts a sign-in. When one has run out, the chat says so and names the command.

## Trying it without installing

This changes nothing outside the repo's folder and `~/.local/share/jdesk_dev`. From the repo root:

```bash
pnpm install
```

```bash
pnpm build
```

Start the helper and leave it running:

```bash
JDESK_INSTANCE=dev JDESK_INTERFACE="$PWD/ui/build" JDESK_ADAPTERS="$PWD/adapters" cargo run -p jdesk -- serve
```

In a second terminal, print a start address and open it in a browser on the same PC. It works once, within 5 minutes:

```bash
JDESK_INSTANCE=dev cargo run -p jdesk -- open
```

Then start a chat:

1. Press the plus at the top left and choose a folder.
2. Pick a model. The model decides which agent runs the chat. The Settings page has the one that new chats start with.
3. When the folder has hooks or MCP servers of its own, read the list before you press "Trust". They run on your PC.
4. Send a message.

Ctrl+C in the first terminal stops the helper. Chats are kept.

## Where each agent looks

"Set-up" in jdesk shows what each agent has of these, and what one agent has and another lacks.

These paths are inside WSL. A skill or a setting in your Windows home folder is not found.

| Item                           | Claude Code                   | Codex                             | Antigravity                                     |
| ------------------------------ | ----------------------------- | --------------------------------- | ----------------------------------------------- |
| Your skills                    | `~/.claude/skills`            | `~/.agents/skills`                | `~/.agents/skills` or `~/.gemini/config/skills` |
| A project's skills             | `.claude/skills`              | `.agents/skills`                  | `.agents/skills`                                |
| Your instructions              | `~/.claude/CLAUDE.md`         | `~/.codex/AGENTS.md`              | `~/.gemini/AGENTS.md` or `~/.gemini/GEMINI.md`  |
| A repo's instructions          | `CLAUDE.md`                   | `AGENTS.md`, then `CLAUDE.md`     | `AGENTS.md` or `GEMINI.md`                      |
| Your MCP servers in a terminal | `claude mcp add --scope user` | `codex mcp add`                   | `agy mcp add`                                   |
| A project's MCP servers        | `.mcp.json`                   | `.codex/config.toml`              | `.agents/mcp_config.json`                       |
| The default model              | The model picker              | `model` in `~/.codex/config.toml` | The model picker                                |

In jdesk, Codex reads a repo's `CLAUDE.md` when the repo has no `AGENTS.md`. Outside jdesk it needs a setting for that.

### One set of skills for every agent

A skill is a folder with a `SKILL.md` in it, and the three agents read the same format. Keep the real folders in one place and link them from the other, so there is one copy to edit. This links Claude Code's skills for Codex and Antigravity, and leaves any skill that is already there:

```bash
mkdir -p ~/.agents/skills && for skill in ~/.claude/skills/*/; do name=$(basename "$skill"); [ -f "$skill/SKILL.md" ] && [ ! -e ~/.agents/skills/"$name" ] && ln -s "$skill" ~/.agents/skills/"$name"; done
```

- To go the other way, swap the two folders.
- An agent reads its skills when its session starts. In an open chat, a new skill is in the `/` list after the next message to a chat that was asleep, or in a new chat.
- Codex names a skill with a `$` in front, such as `/$review`.
- A skill that names one agent's own tools may not work in another.
- Every skill's description is sent to the agent at the start of a chat, so a long list costs tokens.

### One set of instructions

Keep the text in one file and link the others to it. For your own instructions, with Claude Code's file as the real one:

```bash
[ -e ~/.codex/AGENTS.md ] || ln -s ~/.claude/CLAUDE.md ~/.codex/AGENTS.md
```

```bash
[ -e ~/.gemini/AGENTS.md ] || ln -s ~/.claude/CLAUDE.md ~/.gemini/AGENTS.md
```

An `@file` line in `CLAUDE.md` pulls in another file. That is Claude Code's own feature, so the other agents see only the line.

### MCP servers

"MCP servers" on the Settings page has every server that you have set up in an agent. Switch one on under "Use in every agent", or add a new one with "Add server". jdesk hands each agent the ones that its own config lacks, from the next start of a chat. The agents' own files stay as they are.

- A server is an address with headers, or a command with variables. Mark a token as secret, and the page never shows it again.
- A server that signs in through a browser can't be handed over, and shows "Needs its own sign-in". When it takes an API token, put that in a header, such as `Authorization` with `Bearer <token>`. Otherwise add it with each agent's own command, and sign in once in each CLI.
- A chat in a terminal has only the servers in that CLI's own config. To have a server there too, add it with the command in the table above.
- Antigravity keeps a token that it is handed as plain text in its own database.

## Installing a build

From the repo, `make install` builds the helper and installs it, as a release does. Both make a daily copy that starts when you open it. They add a user service and turn on linger, which starts your services when WSL starts. [Operations](system/operations.md#changes-to-the-pc) lists every change, and `jdesk uninstall` reverses them and keeps the chats.

Name a backup folder on another physical disk from the one that holds WSL:

```bash
make install BACKUP='X:\jdesk backup'
```

The Settings page has a switch that starts jdesk with Windows and keeps it running, and one for each kind of alert. Both are off at first.

You can also name the folder later, under "Backups" on the Settings page.

The daily copy has its own chats. Those of the copy you tried stay in `~/.local/share/jdesk_dev`.

## Problems

| What you see                                                             | Cause and fix                                                                                                                                                                                |
| ------------------------------------------------------------------------ | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| "The '…' model is not supported when using Codex with a ChatGPT account" | Your plan can't use the model named in `~/.codex/config.toml`. Pick another in the model picker, or change the `model` line                                                                  |
| An agent is "Not installed"                                              | Its program is not on the `PATH` of your login shell inside WSL, nor in `~/.local/bin`. A program on a Windows drive does not count. Press "Check" on the Settings page after you install it |
| An agent needs a newer version                                           | It is older than its adapter takes. The Settings page has the command that updates it                                                                                                        |
| "Node not found"                                                         | `node` is not on the `PATH` of your login shell inside WSL                                                                                                                                   |
| "Adapter not installed"                                                  | `pnpm install` has not fetched it, or `JDESK_ADAPTERS` is not set                                                                                                                            |
| A skill is missing from the `/` list                                     | It is not in a folder that this agent reads, or the session started before it was added                                                                                                      |
| Claude Code says "Unable to read managed policy settings"                | WSL has lost its connection to the C drive: `ls /mnt/c` fails. Run `wsl --shutdown` in PowerShell, which ends everything in WSL, then open WSL again                                         |
| "This start address has been used or is too old"                         | Print a new one with `open`                                                                                                                                                                  |
| The helper says that a port is in use                                    | Another copy runs already. `JDESK_INSTANCE=dev cargo run -p jdesk -- status` shows it                                                                                                        |

## For an agent

To have an agent do the set-up, open it in the folder that holds this repo and send:

```text
Read docs/getting-started.md and set up jdesk for me. Follow its section "For an agent".
```

### Rules

- Look first, and change nothing until the user has said yes to a list of the exact changes.
- Never print, copy or move a token, a password or a sign-in file. That covers `~/.claude/.credentials.json`, `~/.codex/auth.json` and the values of environment variables in an MCP server's settings. Name a server, and leave its values out.
- Never overwrite or delete a skill, an instructions file or a setting that exists. When two files differ, show the difference and ask.
- Leave every sign-in to the user.
- Install the daily copy only when the user asks for it.

### Steps

1. **Check the [requirements](#requirements).** Report what is missing, with the vendor's own install page. Ask before you install anything.
2. **List what the user has,** as one table: for each CLI, whether it is installed and signed in, its instructions file, the names of its skills and the names of its MCP servers. Use the paths in [Where each agent looks](#where-each-agent-looks).
3. **Propose the changes.** Say which skills to link, which instructions file to share and which MCP servers to add on the Settings page. Point out a skill that names one agent's own tools, and an instructions file with `@file` lines.
4. **Make the changes** the user said yes to, one at a time.
5. **Build and start jdesk** as in [Trying it without installing](#trying-it-without-installing). Give the user the start address. Don't open it yourself, because it works only once.
6. **Tell the agents what a chat can draw,** if the user wants it: a line in the shared instructions file that says replies are drawn as Markdown, and a ` ```mermaid ` block as a diagram.
7. **Check the result.** `JDESK_INSTANCE=dev cargo run -p jdesk -- status` lists the programs and adapters it found. Ask the user to start a chat with each agent and type `/`, to see that the skills are there.
8. **Report** what changed, how to undo each change, and what is left for the user, such as a sign-in.
