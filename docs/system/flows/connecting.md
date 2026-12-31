---
title: Connecting
tags: [ai_made, jdesk, docs]
---

# Connecting

How a browser signs in, and how it keeps its rows up to date. [API](../api.md) lists every message.

## Sign-in

```mermaid
sequenceDiagram
  actor User
  participant Open as jdesk open
  participant Helper as jdesk serve
  participant Browser
  User->>Open: run
  Open->>Helper: ask for a start address (helper.sock)
  Helper->>Helper: check the caller is in no chat's scope
  Helper->>Helper: keep a hash of a new start token
  Helper-->>Open: address with the token
  Open-->>User: print the address
  User->>Browser: open the address
  Browser->>Helper: GET /start?token=...
  Helper->>Helper: drop the start token, save a hash of a new session
  Helper-->>Browser: cookie, and a redirect to /#page_secret=...
  Browser->>Helper: GET /
  Helper-->>Browser: the interface
  Browser->>Browser: move the page secret from the address to localStorage
```

The start token works once. The cookie and the page secret work for a year and after a restart of the helper. A page that gets `not_signed_in`, or 401 from `/api`, asks the user to run `jdesk open` again.

## Catching up

```mermaid
sequenceDiagram
  participant Client
  participant Helper
  participant Writer as Writer thread
  Client->>Helper: open /api with the cookie
  Client->>Helper: hello, with the page secret
  Helper->>Writer: listen to its messages
  Helper-->>Client: change 40, run A
  Client->>Helper: chats.list
  Helper-->>Client: chats, read at change 40
  Writer-->>Client: changed (41)
  Note over Client,Helper: the connection drops, and 42 to 45 are written
  Client->>Helper: open /api, hello
  Helper-->>Client: change 45, run A
  Client->>Helper: changes.since 41
  Helper-->>Client: rows of 42 to 45
  Writer-->>Client: changed (46)
```

The client catches up only when `run_id` is the one it had before. A different one means that the helper has restarted, perhaps on a restored database, so the client drops every row it holds and starts again from `chats.list`.

The helper starts to listen before it reads the change number for `hello`, so no write falls between the two. A client can get a row twice, once in a read and once in `changed`. It keeps the copy with the higher change number.

A client that reads too slowly gets `behind` in place of the messages it missed. It catches up in the same way, from the last change number it had before `behind`.

A chat's `generation` goes up when the chat is rebuilt. A client that was away when it happened sees a higher `generation` on the chat's row in `changes.since`. It drops the chat's rows and asks for `chat.history` again, as it does for `gone`. [API](../api.md#a-new-generation) has the rule.
