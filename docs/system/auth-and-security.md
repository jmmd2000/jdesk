---
title: Auth and security
tags: [ai_made, jdesk, docs]
---

# Auth and security

jdesk has one user. A browser signs in with a start address from the command line, and a cookie and a page secret keep it signed in. [Connecting](flows/connecting.md) shows the steps.

## Threats

| Threat                                                     | Guard                                                                                                         |
| ---------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------- |
| A page on the internet or on another local port            | `Host`, `Origin` and fetch-site checks, and a cookie that other sites can't send                              |
| A web server on another local port that is sent the cookie | The page secret, which that server never gets                                                                 |
| Another machine                                            | The port is open on `127.0.0.1` only                                                                          |
| A name that points at `127.0.0.1`                          | `Host` must be `127.0.0.1` with the port. `localhost` is refused too                                          |
| Text from an agent that holds a script                     | The content policy                                                                                            |
| A page that an agent made                                  | A port of its own, a sandbox and no network. See [Artefacts](artefacts.md#html-pages)                         |
| A page that wants to speak for the user                    | It can only post answers. The user sees the exact message and sends it. See [Artefacts](artefacts.md#answers) |
| A folder that makes an agent run something                 | The user is asked first. See [Trusted folders](#trusted-folders)                                              |
| An agent that asks for a start address by mistake          | The helper refuses a caller inside a chat's scope                                                             |
| A page in the window that calls Windows                    | No page gets a command. See [The window](#the-window)                                                         |
| A chat's text that ends up in a Windows command            | It goes to a fixed script as JSON on standard input. See [Alerts](alerts.md#alerts)                           |
| A program that calls jdesk's own MCP server                | A token for each start of a chat's agent. See [below](#jdesks-own-mcp-server)                                 |
| A copy of the data folder                                  | The folder is private to its owner, and holds only hashes of the tokens of a sign-in                          |
| A token of an MCP server that ends up in a chat's record   | It is hidden in every line first. See [MCP servers](mcp-servers.md#secrets)                                   |
| A secret in a chat that is summed up                       | It is hidden in the text before the text goes to the summary model, when its shape or its name gives it away  |

These guards don't stop a program that runs as the same user and means to get in. It can read the data folder and the browser's own files. They also don't stop a program that takes the helper's port while the helper is stopped. A browser gives that program's page the same storage and cookie.

## Tokens

| Token          | Lasts                     | Kept as                                                          |
| -------------- | ------------------------- | ---------------------------------------------------------------- |
| Start          | One use, within 5 minutes | A SHA-256 hash in memory. It ends when the helper stops          |
| Session cookie | A year from the sign-in   | A SHA-256 hash in `sessions.json`, which only the owner can read |
| Page secret    | As long as its cookie     | A SHA-256 hash beside the cookie's                               |
| Agent          | As long as the agent runs | A SHA-256 hash in memory, with the ID of its chat                |

Each is 32 random bytes, written as 64 hexadecimal digits. A second browser gets a cookie and a page secret of its own. To sign every browser out, stop the helper, delete `sessions.json` and start it again. A `sessions.json` that can't be read signs every browser out too, with a line in the log.

## Cookie

The cookie is `jdesk_<port>`, with `HttpOnly`, `SameSite=Strict` and `Path=/`. It has no `Secure`, because the address is plain HTTP on the same machine.

A browser sends a cookie for `127.0.0.1` to every port on it. The port in the name keeps the daily and development copies apart. It also means another web server on `127.0.0.1` that the same browser opens is sent the cookie.

A page on another port can set a cookie of the same name. A request is signed in when any cookie of that name is a known session.

## Page secret

The cookie alone does not open the API. A web server that was sent the cookie can connect to `/api` itself, with any `Host` and `Origin` it likes. It does not have the page secret.

1. `/start` redirects to `/#page_secret=<secret>`. A browser keeps the part after `#` to itself and sends it to no server. With `&to=`, it leads to the Desk or to a chat instead, and to no other place.
2. The page moves the secret to its `localStorage`, which a browser keeps apart for each port, and takes it out of the address.
3. The page sends it in `hello`. A secret that is missing, or that belongs to another cookie, gets `not_signed_in`.

`POST /content` needs it too, in the header `X-Page-Secret`. `GET /content/<hash>` needs the cookie alone, because an `<img>` can't send a header. The hash is of the file's bytes, so a server that has the cookie can't guess one.

A browser that has the cookie and has lost the secret, such as after its site data was cleared, signs in again with `jdesk open`. The new session replaces the cookie, and the helper forgets the session of the old one.

## Header checks

These run on every request, before anything else. A request that fails one gets 403.

| Header           | Rule                                                                                    |
| ---------------- | --------------------------------------------------------------------------------------- |
| `Host`           | Must be `127.0.0.1:<port>`                                                              |
| `Origin`         | Must be `http://127.0.0.1:<port>` when it is there. The WebSocket and any write need it |
| `Sec-Fetch-Site` | Must be `same-origin` or `none` when it is there                                        |

`/mcp` has the same rules, except that a write needs no `Origin`. A program sends none.

## jdesk's own MCP server

`POST /mcp` lets the agent of a chat start [subagents in other agents](flows/cross-agent-subagents.md). It needs an `Authorization` header with the token that the agent got with its session. The cookie opens nothing there.

- A token names one chat, so an agent can start and read only the subagents of its own chat.
- It is made at each start of the agent and ends with it. A subagent gets none.
- It is hidden in the trace and in all that the agent says, as the [secrets of the user's servers](mcp-servers.md#secrets) are.
- A subagent never asks less than the chat that started it, and a folder has to be trusted for its agent.

A command that the agent runs could find the token and call the server. It can then do what the agent itself can: start four subagents in a turn.

## Content policy

The page goes out with a `Content-Security-Policy` header:

- Scripts, connections, images, fonts and everything else come from the helper only.
- A frame comes only from the helper's port for artefacts.
- Styles may be inline. Svelte's transitions and `style` attributes need it.
- The page can't be put in a frame, and it can't send a form.

SvelteKit's start script is written in the page, so the policy allows it by its hash. The helper works the hash out from the built page each time it sends it.

Every other answer from the interface's folder has a policy that allows nothing and forbids framing. That includes the page's own file under another spelling of its path, such as `/%69ndex.html`.

The interface's files and `/health` need no cookie. They hold nothing private.

A content file goes out with a policy that allows nothing, with `nosniff`, and with its own type only when it is an image. So a page that an agent wrote can't run from there.

## Trusted folders

An agent may run a folder's hooks and start its MCP servers without asking, so a repo that was just cloned could run anything. The helper asks first.

```mermaid
flowchart TD
  asked["chat.start, chat.prompt or chat.releaseQueue"] --> list[List what the folder would make this agent run]
  list --> any{Anything?}
  any -- no --> go[Go on]
  any -- yes --> same{Is it the list that was allowed?}
  same -- yes --> go
  same -- no --> refuse[folder_not_trusted, and nothing is saved]
```

- The agent's trait names the files to read, and reads the hooks and servers out of each.
- In a git repo, the folders above the chat's folder count too, up to the repo's own.
- When the home folder is a git repo, its own `.claude` and `.codex` folders are left out. They hold the user's settings, which every chat loads.
- A file that can't be read or understood counts as something to run.
- The yes is for one folder, one agent and one exact list. A changed command, argument or variable needs a new yes. A change inside a script that a command names does not show.
- `folder.files` and the search for a repo start `git` with its `core.fsmonitor` setting turned off, because a repo can name a program there.

## The window

The [Windows window](window.md) shows the helper's page, which is remote content to Tauri. A page can call only what a capability of Tauri allows. The list is empty.

| Capability | Reason |
| ---------- | ------ |
| None       |        |

So the interface has the same reach in the window as in a browser.

- **Sign-in.** The window runs `jdesk open` through `wsl.exe` at each start, with an argument list and no shell. It takes only `http://127.0.0.1:<port>/start?token=<64 hexadecimal digits>`, and passes it to the web view. It keeps the port and not the token, and shows neither on a failure of the address.
- **Sessions.** The web view keeps the cookie and the page secret in a profile of its own, under `%LOCALAPPDATA%\dev.jdesk.desktop`. The next sign-in ends the session of the last one.
- **The window's page.** It can be the helper's address or the window's own pages. A web address that is anything else opens in the default browser, and an address that is not of the web is not opened. This also holds for the port for artefacts. It can only be a frame, with its sandbox as in a browser.
- **Links to a chat.** Any program can open a `jdesk:` link, and so can a web page once the browser has asked. The window takes only the Desk or a chat's ID, of letters, digits and dashes. All it does is show that page.
- **The number on the taskbar icon.** The window reads it from the page's title, so the page needs no command for it.
- **The window's own pages.** Two small pages show the wait and a problem. They have a policy with scripts and styles of their own only. "Try again" is a link that the window sees, because they have no command to call either.

## Start addresses and chat scopes

`jdesk open` talks to the helper over `helper.sock`. The helper asks the kernel which process is calling and reads that process's control group. It refuses when the group is inside a scope named `jdesk-<instance>-<hash>-<chat>-<number>.scope`, or when it can't read the group.

The socket also takes made-up rows for the tests. Only a test instance accepts them.
