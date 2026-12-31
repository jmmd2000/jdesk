---
title: Auth and security
tags: [ai_made, jdesk, docs]
---

# Auth and security

jdesk has one user. A browser signs in with a start address from the command line, and a cookie and a page secret keep it signed in. [Connecting](flows/connecting.md) shows the steps.

## Threats

| Threat                                                     | Guard                                                                            |
| ---------------------------------------------------------- | -------------------------------------------------------------------------------- |
| A page on the internet or on another local port            | `Host`, `Origin` and fetch-site checks, and a cookie that other sites can't send |
| A web server on another local port that is sent the cookie | The page secret, which that server never gets                                    |
| Another machine                                            | The port is open on `127.0.0.1` only                                             |
| A name that points at `127.0.0.1`                          | `Host` must be `127.0.0.1` with the port. `localhost` is refused too             |
| Text from an agent that holds a script                     | The content policy                                                               |
| An agent that asks for a start address by mistake          | The helper refuses a caller inside a chat's scope                                |
| A copy of the data folder                                  | The folder is private to its owner, and holds only hashes of the tokens          |

These guards don't stop a program that runs as the same user and means to get in. It can read the data folder and the browser's own files. They also don't stop a program that takes the helper's port while the helper is stopped. A browser gives that program's page the same storage and cookie.

## Tokens

| Token          | Lasts                     | Kept as                                                          |
| -------------- | ------------------------- | ---------------------------------------------------------------- |
| Start          | One use, within 5 minutes | A SHA-256 hash in memory. It ends when the helper stops          |
| Session cookie | A year from the sign-in   | A SHA-256 hash in `sessions.json`, which only the owner can read |
| Page secret    | As long as its cookie     | A SHA-256 hash beside the cookie's                               |

Each is 32 random bytes, written as 64 hexadecimal digits. A second browser gets a cookie and a page secret of its own. To sign every browser out, stop the helper, delete `sessions.json` and start it again. A `sessions.json` that can't be read signs every browser out too, with a line in the log.

## Cookie

The cookie is `jdesk_<port>`, with `HttpOnly`, `SameSite=Strict` and `Path=/`. It has no `Secure`, because the address is plain HTTP on the same machine.

A browser sends a cookie for `127.0.0.1` to every port on it. The port in the name keeps the daily and development copies apart. It also means another web server on `127.0.0.1` that the same browser opens is sent the cookie.

A page on another port can set a cookie of the same name. A request is signed in when any cookie of that name is a known session.

## Page secret

The cookie alone does not open the API. A web server that was sent the cookie can connect to `/api` itself, with any `Host` and `Origin` it likes. It does not have the page secret.

1. `/start` redirects to `/#page_secret=<secret>`. A browser keeps the part after `#` to itself and sends it to no server.
2. The page moves the secret to its `localStorage`, which a browser keeps apart for each port, and takes it out of the address.
3. The page sends it in `hello`. A secret that is missing, or that belongs to another cookie, gets `not_signed_in`.

A browser that has the cookie and has lost the secret, such as after its site data was cleared, signs in again with `jdesk open`. The new session replaces the cookie.

## Header checks

These run on every request, before anything else. A request that fails one gets 403.

| Header           | Rule                                                                                    |
| ---------------- | --------------------------------------------------------------------------------------- |
| `Host`           | Must be `127.0.0.1:<port>`                                                              |
| `Origin`         | Must be `http://127.0.0.1:<port>` when it is there. The WebSocket and any write need it |
| `Sec-Fetch-Site` | Must be `same-origin` or `none` when it is there                                        |

## Content policy

The page goes out with a `Content-Security-Policy` header:

- Scripts, connections, images, fonts and everything else come from the helper only.
- Styles may be inline. Svelte's transitions and `style` attributes need it.
- The page can't be put in a frame, and it can't send a form.

SvelteKit's start script is written in the page, so the policy allows it by its hash. The helper works the hash out from the built page each time it sends it.

Every other answer from the interface's folder has a policy that allows nothing and forbids framing. That includes the page's own file under another spelling of its path, such as `/%69ndex.html`.

The interface's files and `/health` need no cookie. They hold nothing private.

## Start addresses and chat scopes

`jdesk open` talks to the helper over `helper.sock`. The helper asks the kernel which process is calling and reads that process's control group. It refuses when the group is inside a scope named `jdesk-<instance>-<chat>-<number>.scope`, or when it can't read the group. No agent runs in jdesk yet, so nothing makes such a scope today.

The socket also takes made-up rows for the tests. Only a test instance accepts them.
