---
title: API
tags: [ai_made, jdesk, docs]
---

# API

The helper listens on `127.0.0.1` only. One port carries the interface, the WebSocket and the routes below. [Auth and security](auth-and-security.md) covers the sign-in and the header checks.

At most 128 connections are open at once, WebSockets included. One more waits until another closes. A connection that takes over 10 seconds to send a request's headers, or that is idle for as long between requests, is closed.

## Routes

| Route                  | Needs the cookie | Answers                                                                                                                      |
| ---------------------- | ---------------- | ---------------------------------------------------------------------------------------------------------------------------- |
| `GET /health`          | No               | `{ status, version, gitSHA, builtAt }` after `select 1`. 503 with `status: "unhealthy"` when that fails                      |
| `GET /start?token=...` | No               | Swaps a one-time token for the cookie and the page secret, and redirects to `/#page_secret=...`. 403 for a used or old token |
| `/api`                 | Yes              | The WebSocket. 401 with no cookie                                                                                            |
| Anything else          | No               | A file of the built interface, or its page when there is no such file                                                        |

A page can't read why a WebSocket failed. A plain `fetch("/api")` tells it: 401 means no good cookie, 400 or 426 means a good one, and no answer means the helper is not there.

## Messages

Each message is one JSON-RPC 2.0 object in a text frame. Field names are in snake case. `ui/src/lib/generated/api.ts` has the type of every message and row.

The first message must be `hello`. After an error to it, the helper closes the socket. `page_secret` is the secret of the page's sign-in. See [Page secret](auth-and-security.md#page-secret).

### Methods

| Method          | Parameters                                | Result                                       |
| --------------- | ----------------------------------------- | -------------------------------------------- |
| `hello`         | `api_version`, `page_secret`              | `api_version`, `version`, `run_id`, `change` |
| `chats.list`    | `before`, `limit`, both optional          | `change`, `chats`, `related`, `next`         |
| `chat.history`  | `chat_id`, and optional `before`, `limit` | `change`, `rows`, `related`, `next`          |
| `changes.since` | `change`, and optional `limit`            | `change`, `rows`, `more`                     |

- **Rows** come as `{ "table": "message", "row": { ... } }`. [Data model](data-model.md) lists the tables.
- **`change`** in `chats.list` and `chat.history` is the change number of the snapshot the page was read from. A client keeps the copy of a row with the higher change number.
- **`run_id`** is new each time the helper starts. A client that sees a different one drops every row it holds and loads again. An older database may have been restored while the helper was stopped, and its change numbers then stand for other rows.
- **`limit`** is from 1 to 200. It is 50 when left out, and 200 for `changes.since`.
- **`next`** goes back as `before` for the next page. It is null on the last page.

`chats.list` gives the chats that are not archived, the latest activity first. `related` holds what each chat's state is read from: its newest segment, its newest turn with that turn's segment, its open approvals and questions, and its prompts that wait to be sent. A waiting prompt's row goes when the prompt is sent, with no message of its own: the turn that then arrives has the prompt's ID. A prompt that the user took out of the queue comes as its row with `removed_at` set, and a client drops it.

`chat.history` gives a chat's messages, tool calls, approvals and questions, newest first. `related` holds the turns those rows belong to, with their segments, subagents and usage. A turn that spans two pages comes with both.

`changes.since` gives the rows written after a change number, the oldest change first. `change` in the reply is the number to ask from next. While `more` is true, there is another page. One write is never split, so a page can hold more rows than its limit. A number higher than the helper's own gets the helper's own number back with no rows. A client asks only with a number from the same `run_id`.

### Messages from the helper

| Method      | Parameters                        | Meaning                                                                                                           |
| ----------- | --------------------------------- | ----------------------------------------------------------------------------------------------------------------- |
| `changed`   | `change`, `rows`                  | One write. Each row is whole, as it is after the write                                                            |
| `gone`      | `chat_id`, `generation`, `change` | The chat was rebuilt or deleted. See [A new generation](#a-new-generation). The `changed` of the write comes next |
| `behind`    | None                              | The client missed messages. It asks for `changes.since` the last number it had before this                        |
| `heartbeat` | None                              | Sent every 5 seconds                                                                                              |

A client may be 256 messages behind before it gets `behind`.

### A new generation

A chat's `generation` goes up when the chat is rebuilt or deleted. A client learns of it from `gone`, or from the chat's row in `changes.since`. It then does two things, in this order:

1. It drops the rows it holds of that chat, except the chat's own row and its queued prompts.
2. It asks for `chat.history` again. `unknown_chat` means that the chat was deleted, and the rows kept in step 1 go too.

The second step is always needed. The rows of the rebuild may be written before the generation goes up, so the client may have had them already and dropped them in the first step. They don't come again.

In `changes.since`, the client takes every page first, and then does this once for each such chat.

### Errors

An error has a JSON-RPC number, a message in words and a stable `data.code`.

| `data.code`      | Number | Meaning                                                                     |
| ---------------- | ------ | --------------------------------------------------------------------------- |
| `bad_request`    | -32600 | Not a JSON-RPC request                                                      |
| `unknown_method` | -32601 | No such method                                                              |
| `bad_params`     | -32602 | A parameter is missing, unknown or out of range                             |
| `internal`       | -32603 | The helper failed. Its log has the reason                                   |
| `hello_first`    | -32000 | The first message was not `hello`. The socket closes                        |
| `wrong_version`  | -32000 | The API versions differ. The text names both. It closes                     |
| `not_signed_in`  | -32000 | The page secret is missing or wrong. It closes, and the user signs in again |
| `unknown_chat`   | -32000 | No such chat                                                                |

## Types

The Rust types in `crates/jdesk-core/src/api.rs` and `record.rs` are the source. `pnpm types` writes the TypeScript copy with the `ts-rs` crate, and `pnpm typecheck` fails when the two differ.

The copy can't say everything. It has no whole numbers or ranges, only `number`. JSON that jdesk passes on is `JsonValue`. `RequestMessage` and `ReplyMessage` don't tie a method to its parameters and result, so `Methods` lists the pairs.

`API_VERSION` in `api.rs` goes up when a change breaks an older interface.
