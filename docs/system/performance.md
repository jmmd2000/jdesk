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

The sending tab draws the message at once. The helper checks whether another program has the session open before it sends the prompt. For Claude, an unchanged transcript can skip the history read. The check costs a directory listing, file metadata reads and the existing open-session check. See [Chats from outside](flows/outside-chats.md#a-prompt).

A debug helper with a 301 MB fake session took 42.7 seconds to bring in the whole history. With a history check for every send, the prompt requests took 2.25 to 3.01 seconds. Typing in a sleeping shared chat started a check that took 2.44 seconds. Typing now leaves that check to Send.

On a made-up 303 MB Claude transcript, a fresh Claude adapter took 0.99 to 1.02 seconds to answer an unchanged cursor, with no history updates. The same adapter answered the cursor again in 1.6 ms while its own checkpoint was still in memory.

A second test used the real reader on a 303 MB transcript and sent prompts to a fake agent. Send to agent receipt took 1.37 to 1.41 seconds on a warm chat when metadata could not confirm the history. With a matching mark it took 21 to 25 ms. If a write changes the mark, Send needs the reader until a new mark is confirmed.

## What keeps it fast

- **One script and one stylesheet.** The browser keeps them for good, so a page that is opened later fetches nothing but its rows.
- **An agent that starts while the user types.** See [One turn](flows/one-turn.md).
- **Pages of a thread.** A chat opens with its newest rows, and the older ones come when the user scrolls to them.
- **One block of a growing reply.** New text is drawn at most 20 times a second, and only the last block of the Markdown is read and drawn again.
- **No effect before a fast chat.** The [loading effect](interface.md) starts after 400 ms.

## Automatic agent starts

Three fresh helpers ran with fake agents for ten minutes. The Codex stand-in rewrote its sign-in file at each start. The counts from the stand-ins matched the helper's last-hour counters.

| Window        | Claude | Codex | Antigravity |
| ------------- | -----: | ----: | ----------: |
| Closed        |      1 |     1 |           1 |
| Open and idle |      4 |     4 |           4 |
| Chat at work  |      4 |     4 |           4 |

The closed helper checked each sign-in once. Each open page also asked for a list of outside chats and two readings of the plan figures. The working chat started Claude once for the user's prompt, in addition to the automatic starts in the table.

Each automatic start checks a bounded in-memory list. The budget adds no database reads or writes. A sign-in look reads file metadata every 20 seconds. An agent with no sign-in file can run its status command once every five minutes.

## Gallery previews

In Chromium a scroll through 60 web pages at 1440 × 900 held at most eight preview frames. Its 95th-percentile frame interval was 16.8 ms. A preview near the viewport reads its cached source, asks for a one-use address if it has static content and loads one frame. It releases the frame when the tile leaves the area. A gallery at rest schedules no preview requests.

## Step output

A command in a fake session produced 10 MiB of text. In Chromium with a debug helper, opening the step fetched 33,713 bytes and appeared in 764 ms, with no main-thread long task and a 22 ms longest frame gap. Show all fetched 10,769,219 bytes and appeared in 2.92 seconds, with one main-thread long task of 1.37 seconds while laying out the full text. The full response is bigger than the input because JSON escapes its line breaks.

Opening a step reads one row and, for long text, its content file. The helper redacts the whole result before it cuts an excerpt, including secrets that span the cut. At most two step reads run together. An open step keeps one read in flight and takes the newest update half a second after it. A Codex command appends each output piece to a spool. Its row is updated at most every 250 ms, as for the text of a message. The full text is kept once the command ends.
