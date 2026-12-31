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

| Method              | Parameters                                                        | Result                                       |
| ------------------- | ----------------------------------------------------------------- | -------------------------------------------- |
| `hello`             | `api_version`, `page_secret`                                      | `api_version`, `version`, `run_id`, `change` |
| `chats.list`        | `before`, `limit`, both optional                                  | `change`, `chats`, `related`, `next`         |
| `chat.history`      | `chat_id`, and optional `before`, `limit`                         | `change`, `rows`, `related`, `next`          |
| `changes.since`     | `change`, and optional `limit`                                    | `change`, `rows`, `more`                     |
| `chat.start`        | `folder`, `agent`, `text`, and optional `model`, `effort`, `mode` | `chat_id`                                    |
| `chat.prompt`       | `chat_id`, `text`                                                 | Nothing                                      |
| `chat.removePrompt` | `chat_id`, `prompt_id`                                            | Nothing                                      |
| `chat.releaseQueue` | `chat_id`                                                         | Nothing                                      |
| `chat.cancel`       | `chat_id`, `turn_id` or null                                      | Nothing                                      |
| `chat.seen`         | `chat_id`, `change`                                               | Nothing                                      |
| `approval.answer`   | `id`, `option_id`                                                 | Nothing                                      |
| `question.answer`   | `id`, `answer`                                                    | Nothing                                      |

- **Rows** come as `{ "table": "message", "row": { ... } }`. [Data model](data-model.md) lists the tables.
- **`change`** in `chats.list` and `chat.history` is the change number of the snapshot the page was read from. A client keeps the copy of a row with the higher change number.
- **`run_id`** is new each time the helper starts. A client that sees a different one drops every row it holds and loads again. An older database may have been restored while the helper was stopped, and its change numbers then stand for other rows.
- **`limit`** is from 1 to 200. It is 50 when left out, and 200 for `changes.since`.
- **`next`** goes back as `before` for the next page. It is null on the last page.

`chats.list` gives the chats that are not archived, the latest activity first. `related` holds what each chat's state is read from: its newest segment, its newest turn with that turn's segment, its open approvals and questions, and its prompts that wait to be sent. A waiting prompt's row goes when the prompt is sent, with no message of its own: the turn that then arrives has the prompt's ID. A prompt that the user took out of the queue comes as its row with `removed_at` set, and a client drops it.

`chat.history` gives a chat's messages, tool calls, approvals and questions, newest first. `related` holds the turns those rows belong to, with their segments, subagents and usage. A turn that spans two pages comes with both.

`changes.since` gives the rows written after a change number, the oldest change first. `change` in the reply is the number to ask from next. While `more` is true, there is another page. One write is never split, so a page can hold more rows than its limit. A number higher than the helper's own gets the helper's own number back with no rows. A client asks only with a number from the same `run_id`.

### What a chat can be asked

A method with nothing to tell replies with `{}`. What it did comes in `changed`, and the `changed` of a new chat comes before the reply to `chat.start`. A method that fails has saved nothing.

- **`chat.start`** takes a folder as a full path, or one that starts with `~`. With no `mode`, the chat gets the mode in which the agent asks before it acts. The reply does not wait for the agent. A start that fails later leaves its reason in `chat.last_error`.
- **`chat.prompt`** puts the prompt in the queue. It goes out at once when the chat is free, and it wakes a chat that sleeps. In a chat whose queue is held it only waits.
- **`chat.releaseQueue`** sends the prompts that are held, and wakes the chat for them.
- **`chat.cancel`** names the turn, so a cancel that comes late can't hit the next one. A null `turn_id` cancels what a turn left running in the background, and stops the agent with it. Work that has ended gets `not_running`.
- **`chat.seen`** keeps the highest number it was given.
- **`approval.answer`** takes the `optionId` of one of the approval's options. **`question.answer`** takes `{ "action": "accept", "content": { ... } }` with the form's values, or `{ "action": "decline" }`. The first answer wins, from whichever client, and a later one gets `already_answered`.

### Messages from the helper

| Method      | Parameters                        | Meaning                                                                                                           |
| ----------- | --------------------------------- | ----------------------------------------------------------------------------------------------------------------- |
| `changed`   | `change`, `rows`                  | One write. Each row is whole, as it is after the write                                                            |
| `stream`    | `id`, `offset`, `text`            | New text of a message that is still being written. See [Text as it is written](#text-as-it-is-written)            |
| `gone`      | `chat_id`, `generation`, `change` | The chat was rebuilt or deleted. See [A new generation](#a-new-generation). The `changed` of the write comes next |
| `behind`    | None                              | The client missed messages. It asks for `changes.since` the last number it had before this                        |
| `heartbeat` | None                              | Sent every 5 seconds                                                                                              |

A client may be 256 messages behind before it gets `behind`.

### Text as it is written

`stream` carries the new text at the end of one message. `id` is the message's ID. `offset` is where the text starts, in UTF-16 units, as JavaScript counts a string's length. The message's row has come before in a `changed`, and the row is saved with its newest text about four times a second.

A client adds the text when `offset` is the length of the text it holds. Otherwise it leaves the message out, and the next `changed` brings the whole row.

A message over 256 KB keeps only its start in the row, with `text_bytes` set. Its `stream` messages go on, and a client that wants the whole text reads the content file once `final` is true.

### A new generation

A chat's `generation` goes up when the chat is rebuilt or deleted. A client learns of it from `gone`, or from the chat's row in `changes.since`. It then does two things, in this order:

1. It drops the rows it holds of that chat, except the chat's own row and its queued prompts.
2. It asks for `chat.history` again. `unknown_chat` means that the chat was deleted, and the rows kept in step 1 go too.

The second step is always needed. The rows of the rebuild may be written before the generation goes up, so the client may have had them already and dropped them in the first step. They don't come again.

In `changes.since`, the client takes every page first, and then does this once for each such chat.

### Errors

An error has a JSON-RPC number, a message in words and a stable `data.code`.

| `data.code`         | Number | Meaning                                                                     |
| ------------------- | ------ | --------------------------------------------------------------------------- |
| `bad_request`       | -32600 | Not a JSON-RPC request                                                      |
| `unknown_method`    | -32601 | No such method                                                              |
| `bad_params`        | -32602 | A parameter is missing, unknown or out of range                             |
| `internal`          | -32603 | The helper failed. Its log has the reason                                   |
| `hello_first`       | -32000 | The first message was not `hello`. The socket closes                        |
| `wrong_version`     | -32000 | The API versions differ. The text names both. It closes                     |
| `not_signed_in`     | -32000 | The page secret is missing or wrong. It closes, and the user signs in again |
| `unknown_chat`      | -32000 | No such chat                                                                |
| `unknown_request`   | -32000 | No such approval or question                                                |
| `agent_unavailable` | -32000 | The agent can't be started on this PC                                       |
| `folder_missing`    | -32000 | No such folder                                                              |
| `live_limit`        | -32000 | As many chats as may be awake are working                                   |
| `low_memory`        | -32000 | Too little memory is free to start an agent                                 |
| `not_running`       | -32000 | The work to cancel has ended                                                |
| `already_answered`  | -32000 | The request has an answer, or its turn has ended                            |
| `not_queued`        | -32000 | The prompt has left the queue                                               |

## Types

The Rust types in `crates/jdesk-core/src/api.rs` and `record.rs` are the source. `pnpm types` writes the TypeScript copy with the `ts-rs` crate, and `pnpm typecheck` fails when the two differ.

The copy can't say everything. It has no whole numbers or ranges, only `number`. JSON that jdesk passes on is `JsonValue`. `RequestMessage` and `ReplyMessage` don't tie a method to its parameters and result, so `Methods` lists the pairs.

`API_VERSION` in `api.rs` goes up when a change breaks an older interface.
