---
title: Performance
tags: [ai_made, jdesk, docs]
---

# Performance

## Limits

| What                                                      | Slow from                    | How it shows                                                 |
| --------------------------------------------------------- | ---------------------------- | ------------------------------------------------------------ |
| Opening a chat or a page, from the click to what is in it | 100 ms                       | DevTools, see below                                          |
| A request in the helper                                   | 500 ms                       | `slow request` in the [log](logs.md)                         |
| A request as a page sees it, with the way there and back  | 1 second                     | A line of the page in the [log](logs.md#the-lines-of-a-page) |
| Opening the app, to the first list of chats               | 2 seconds                    | A line of the page in the log                                |
| A key, until its letter shows                             | 50 ms                        | DevTools                                                     |
| A frame while a reply comes or the thread scrolls         | 50 ms                        | DevTools                                                     |
| What jdesk adds before the first word of a new chat       | 500 ms after Send            | The times in the chat's trace                                |
| A screen's reads in a large database                      | 4 times those in a small one | `cargo test -p jdesk-store read_cost`                        |

The first limit and those of a key and a frame are for a quiet PC. The helper logs the load with each slow request, which tells a slow jdesk from a busy PC.

A write never holds up a read. Each of the four readers sees the database as it was when its read began, so a page opens in its usual time while a backup or another write runs. Only the answer to a request that saves something waits for the writer.

## Measuring

Measure a release build with a large database, three times each. Look at the load first, in `/proc/loadavg` and `/proc/pressure/io`.

1. Build with `pnpm build`.
2. Put a copy of a large database in an empty folder whose name ends in `_test`. A file from the [backup folder](operations.md#the-backup-folder) will do. Name it `jdesk.sqlite`. Only its owner may open the folder.
3. Start a test instance on it. The first start takes some seconds. Once it says `ready`, run the last command and open the address that it gives:

   ```bash
   export JDESK_INSTANCE=test JDESK_DATA=/tmp/large_test JDESK_PORT=48650 JDESK_INTERFACE=$PWD/ui/build
   target/release/jdesk serve &
   target/release/jdesk open
   ```

4. Record a click in the Performance panel of DevTools. Do it again with the processor slowed 4 times, which shows what a fast PC hides.
5. Delete the folder. It holds every chat.

The chats of such a copy are real ones. Send nothing in them.

For the time to the first word, compare the trace of a new chat with the agent's own command, `claude -p` or `codex exec`, in the same folder, with the same model and the same variables. A model that thinks first takes some seconds longer, so look at whether both did.

## The test with a large record

`read_cost.rs` in `jdesk-store` makes up a small record of 25 chats and a large one of 400 chats, whose newest has 4,000 turns. It counts SQLite's own steps for each read that a screen waits for, and compares the two. A count is the same on a slow PC, so the test fails only when a read looks through a whole table or a whole chat. Add a read to it when a screen gets a new one.

## Numbers

These are from January 2027, in headless Chromium in WSL, on a quiet PC with 20 threads. The database had about 500 chats, and the longest had about 25,000 rows. Each number is the middle one of three runs.

| What                                               | Normal      | Processor slowed 4 times |
| -------------------------------------------------- | ----------- | ------------------------ |
| Opening the app                                    | 122 ms      | 500 ms                   |
| The longest chat, opened first in a fresh browser  | 104 ms      | 301 ms                   |
| The same chat again                                | 38 ms       | 119 ms                   |
| A chat of usual length                             | 63 ms       | 192 ms                   |
| The Desk, Settings, Search, Artefacts and New chat | 30 to 46 ms | 34 to 118 ms             |
| The slowest key while typing in the longest chat   | 16 ms       | 24 ms                    |
| The main thread while a long reply comes           | 17%         | 69%                      |
| The same in a chat with 1,500 tool calls           | 22%         | 89%                      |
| 95% of the frames in that chat come within         | 22 ms       | 53 ms                    |

The requests of the longest chat that take longest are `chat.changes`, `chat.subagents` and `chat.servers`, with 50 to 65 ms. They read the whole chat, and only the panels wait for them. A search takes 23 ms and a page of the chat list 13 ms.

## Large sessions from outside

A send in an open chat draws one preview in the sending tab. It uses the same request as any other send. The helper still checks whether another program has the session and catches up before it accepts the prompt. After that, it sends only the history cursor to the adapter for a later read when the adapter supports cursors. A reply with no history updates needs no read of the saved thread.

A debug helper with a 301 MB fake session took about 43 seconds to bring in the whole history. Later prompt requests took about 3 seconds, waking an asleep chat took 2.4 seconds, and setting the effort immediately after wake took 3.5 seconds while the session opened. The fake adapter reads its source file to serve each cursor. The helper can avoid processing the old text, but the cost of the adapter opening or reading its own session stays with the adapter. A messages-only import or a rejected cursor can still require the whole history.

## What keeps it fast

- **One script and one stylesheet.** The browser keeps them for good, so a page that is opened later fetches nothing but its rows.
- **An agent that starts while the user types.** See [One turn](flows/one-turn.md).
- **Pages of a thread.** A chat opens with its newest rows, and the older ones come when the user scrolls to them.
- **One block of a growing reply.** New text is drawn at most 20 times a second, and only the last block of the Markdown is read and drawn again.
- **No effect before a fast chat.** The [loading effect](interface.md) starts after 400 ms.
