---
title: MCP servers
tags: [ai_made, jdesk, docs]
---

# MCP servers

The helper hands each agent the MCP servers that it lacks: those of jdesk's own list, and those of another agent that are [switched on for every agent](#servers-of-the-agents). No file of an agent is changed. A chat in a terminal has only what that agent's own config holds.

```mermaid
flowchart TD
  open["A chat starts or wakes"] --> list[Read servers.json]
  list --> shared["Read the servers that are switched on from the configs of their agents"]
  shared --> own["Read the names and addresses in the agent's own config"]
  own --> lacks[Keep the servers that are on and that the agent lacks]
  lacks --> session["session/new or session/resume, with those servers"]
  session --> hidden["The trace gets their names only"]
```

jdesk has a server of its own too, named `jdesk`, with which a chat starts [subagents in other agents](flows/cross-agent-subagents.md). It goes along with the servers that the agent lacks. It is not on the list, and no server on the list can have its name. When the agent's own config has a server of that name, Codex keeps its own one.

A chat that is awake keeps the servers it started with. A change counts from the chat's next start.

The sessions that belong to no chat, such as the one that asks an agent for its models, get no servers. Nothing there calls a tool.

## The list

`servers.json` in the data folder has the list. Only its owner can read it, and no backup has it. The [Settings](interface.md#settings) page changes it, with `servers.list`, `servers.save` and `servers.remove` of the [API](api.md#mcp-servers).

A server is one of two kinds:

| Kind      | Has                                                    |
| --------- | ------------------------------------------------------ |
| `command` | A program, its arguments and its environment variables |
| `http`    | An address and its headers                             |

Each variable and header is secret or not. A list that can't be understood is left as it is. A chat then starts with no servers from jdesk, and the log says so.

## Servers of the agents

The Settings page has one list. It joins jdesk's own servers with those that the user has set up in Claude, Codex and Antigravity. Only the user's own config of each agent is read, the first column [below](#what-an-agent-has-already). The servers of a folder or a plugin are not on the list.

"Use in every agent" is a switch on a server that at least one agent lacks. It is off at first. While it is on, the helper reads the server from its agent's config at each start of a chat, and hands it to the agents that lack it.

- `shared_server` has the name of each server that is on, and the agent whose config it is read from. Nothing else of the server is kept.
- A server that is gone from that config is not handed on, and its row goes. The switch stays for when it is back. A config that can't be read counts as one with no servers.
- Only an agent that [can start](agents.md#the-users-own-programs) has its config read. The servers of one that is too old are not handed on.
- `servers.found` gives the rows and `servers.share` changes the switch. Neither has an address, a command, a header or a variable in it.

`shared_server.rs` decides what is one server and which can be on:

- The same name with the same address or command is one server, also in several agents. A server that is on jdesk's list too has only the switch that it has there.
- The same name with another address or command is a row of its own. Only one server of a name can be on, and a name on jdesk's list is taken.

| Row                          | Reason                                                                                                                                 |
| ---------------------------- | -------------------------------------------------------------------------------------------------------------------------------------- |
| No switch and no text        | Every agent has it                                                                                                                     |
| Name taken by another server | One with the name is on, is on jdesk's list, or is in each agent that would get this one                                               |
| Needs its own sign-in        | The config sets up a sign-in, or the server is on the internet and its config has no key. No sign-in file of an agent is opened        |
| Its variable isn't set       | The config names an environment variable that the login shell did not have when the helper started                                     |
| Other agents can't use it    | It uses SSE, a WebSocket, a working folder or a program that makes its headers, or its name has a character that not every agent takes |

No config says that an agent has signed in to a server. So a public server that needs no key also shows "Needs its own sign-in". "Add server" is the way to hand that one to every agent.

`user_server.rs` reads the three formats:

| Agent       | Address     | Headers                                                    | Variables of the environment         |
| ----------- | ----------- | ---------------------------------------------------------- | ------------------------------------ |
| Claude      | `url`       | `headers`                                                  | `${NAME}` and `${NAME:-usual}`       |
| Codex       | `url`       | `http_headers`, `env_http_headers`, `bearer_token_env_var` | Named by the last two and `env_vars` |
| Antigravity | `serverUrl` | `headers`                                                  | Read as in Claude                    |

A list of tools that an agent's config switches off is not handed on.

## What an agent has already

A server is left out when the agent has one of the same name, or one with the same address under another name. The case of a name does not count. In an address, the case of the scheme and host, the usual port and a slash at the end don't count either.

| Agent       | The user's servers                               | The servers of a folder   |
| ----------- | ------------------------------------------------ | ------------------------- |
| Claude      | `~/.claude.json`, also those kept for the folder | `.mcp.json`               |
| Codex       | `~/.codex/config.toml`                           | `.codex/config.toml`      |
| Antigravity | `~/.gemini/config/mcp_config.json`               | `.agents/mcp_config.json` |

- `server_files` in the agent's trait names them, and `own_servers` reads them. It takes the names and addresses of servers and skips the rest. `user_servers` reads the user's servers in full. No file with a sign-in is opened.
- In a git repo, the folders above the chat's folder count too, up to the repo's own.
- A server that the agent's config has switched off counts as one that it has.
- Servers that come with a plugin of an agent are not looked for. A server that is there too can then show twice.
- A file that can't be read or understood counts as one with no servers. The log names it, without its text.

## The servers of a chat

`chat.servers` joins three things, and the MCP panel shows them:

- **The servers the agent started with.** `segment.servers` keeps their names, and whether each is from the agent's own config or from jdesk. One that jdesk hands on from another agent counts as from jdesk. It is written at each start. A chat that has not started since the column was added has none.
- **What the agent tells of them.** It goes in the segment's `extra` as `server_states`, and a new start clears it.
- **The calls.** `server_call` in the agent's trait finds the server and the tool in a stored tool call. The calls of every agent the chat has had count. A call that was refused doesn't. A server that is known only by its calls, such as one of a plugin, has no `origin`.

| Agent       | Tells of a server that it can't use                                                                    | A call to a tool                                        |
| ----------- | ------------------------------------------------------------------------------------------------------ | ------------------------------------------------------- |
| Claude      | One from jdesk's list that failed or needs a sign-in, as `mcpServerStatus` in the `_meta` of a message | `toolName` is `mcp__<server>__<tool>`                   |
| Codex       | One from jdesk's list that failed, as a failed tool call whose ID starts with `mcp_startup.`           | `is_mcp_tool_call`, and the title is `<server>: <tool>` |
| Antigravity | Nothing                                                                                                | The tool is `call_mcp_tool`, with both names in `args`  |

No agent says over ACP that a server works, or lists the tools of one. So a server with no state is shown without one, and only the tools that were called are named.

Each server has its calls by turn, and the reply has the number of turns in the chat. Turns are counted from 1 over every agent of the chat. A turn that wrote a summary, or that is hidden, doesn't count.

A reply has names and counts only. No address, command, header or variable is in it.

## Marks and images

jdesk's own server and the calls to it are left out.

Each server has a mark: 7 by 7 squares with the right half a mirror of the left one, in one of eight colours. `serverMark.ts` makes both from the name alone, so a name always has the same mark. In the MCP panel a colour means that the chat has called the server, and grey that it has not.

The user can give a server an image instead. It belongs to the name of the server, in the exact way it is written. So it is there for a server of any agent's own config, and again when a server that was removed comes back. A server that gets another name starts with the mark of that name.

```mermaid
sequenceDiagram
  participant Page
  participant Helper
  Page->>Page: Cut the middle of the image to 128 by 128, as a PNG
  Page->>Helper: POST /content, with the bytes
  Helper-->>Page: The hash
  Page->>Helper: servers.setImage, with the name and the hash
  Helper->>Helper: Check the bytes, then save the row
  Helper-->>Page: settings_changed, to every window
  Page->>Helper: servers.images
```

- The helper takes a PNG, JPEG, WebP or GIF of up to 1 MB. It goes by the first bytes and not by a name. An SVG is refused, because it can hold scripts.
- `server_image` has the hash for each name, and the image is a [content file](data-model.md#content-files). So the backup has it, and the [sweep](data-model.md#content-files) deletes it once nothing names it. A new upload stays for a day at least.
- `GET /content/<hash>` serves it, to a signed-in page only.

## Secrets

A secret leaves `servers.json` for one place only: the request that opens a session.

- **The API.** A reply has a secret's name and no text. A save that leaves the text out keeps the old one. A secret that is no longer marked as one needs its text again. An error never quotes what was sent.
- **The trace.** `without_server_details` leaves only the names of the servers in the line that hands them over.
- **What the agent repeats.** `LineLog` hides the text of every secret on the list in each line of the agent, also in its error output, before anything reads the line. So none reaches the trace, a row, the search, a content file or an error. The secret of a header such as `Bearer abc` is also hidden without its first word.
- **The servers of the agents.** What is read of them stays in memory. Each start of a chat hides the secrets of every server that is on, also from the agent that has it by itself. The address counts as a secret, and so does a key in it or in an argument. A header or a variable counts as one unless it is plainly not: a path, a number, an address with no key, or words with no digit in them, under a name that doesn't sound like a secret. A value of under 8 characters is not hidden.
- **The code.** The types that hold a secret have no `Debug`, so none can be printed by mistake.

A secret needs at least 8 characters, because a shorter one can't be told from ordinary text. An address, a command or an argument that holds something shaped like a secret is refused, and so is a value that looks like one and is not marked.

Two things are not covered:

- A message arrives in pieces. A secret that an agent writes out in a message of its own, and that falls on the edge of two pieces, is not found. An agent gets to see one only when it opens a file that holds it.
- An agent may keep what it is handed. Antigravity keeps the headers in its own database for the chat, as plain text. The token of jdesk's own server is there too, and is no use once the agent has ended.
