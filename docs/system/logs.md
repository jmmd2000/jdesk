---
title: Logs
tags: [ai_made, jdesk, docs]
---

# Logs

jdesk writes down what goes wrong and what is slow. A log is a file on this PC, and jdesk sends none of it anywhere.

| Log                   | Holds                                                                    | Limit             |
| --------------------- | ------------------------------------------------------------------------ | ----------------- |
| `logs/helper.log`     | The helper's starts, failures and slow requests, and what its pages tell | 5 MB, two files   |
| `crashes/<time>.json` | A fault in the helper: its place in the code and its message             | One file for each |
| `window.log`          | The window's starts and stops, how it found the helper, and what failed  | 5 MB, two files   |

The first two are in the [data folder](config.md). `window.log` is in Windows, in `%LOCALAPPDATA%\dev.jdesk.desktop\logs`. A log that is full gets `.1` after its name, in place of the one before.

## The helper's lines

```
2026-12-31T23:59:59Z warn slow request chats.list: 812 ms, of which 300 ms waiting for a reader, 0 ms waiting for the writer and 512 ms at work. load 17.20 on 20 cores, 41.07% of the time waiting for a disk, 7.0 GB of memory free
```

A line has the time in UTC, `info`, `warn` or `error`, and the text. The first line of each file and of each run names the version of jdesk.

- **A slow request** took over half a second. `slow.rs` measures it. The time that it waited for one of the four [readers](data-model.md) or for the thread that writes is apart from the rest. A request that starts an agent or asks Windows takes long by itself.
- **The load** is that of the last minute. One that is higher than the number of cores means that other programs kept the PC busy.
- **The wait for a disk** is the part of the last 10 seconds in which some program in WSL waited for one. From about 40% on, jdesk takes seconds to open.

## The lines of a page

```
2026-12-31T23:59:59Z warn page /chat: an error that nothing caught, TypeError "is not a function" at /_app/immutable/bundle.a1.js:1:200, 3 times (2026-12-31T23:59:58Z, Edge 143, build 1798756319858)
```

The page is named without its chat. In brackets are the time in the page, the browser and the build of the interface. The window of jdesk shows as Edge.

| Line                                          | Reason                                                                                      |
| --------------------------------------------- | ------------------------------------------------------------------------------------------- |
| An error, with its type and place             | An error or a promise that nothing caught, or a failure that the page went on after         |
| A script, style, font or picture did not load | The file is named when it is one of jdesk's own                                             |
| The connection closed                         | Code 1006 is a helper that went away. Code 4000 is a page that heard nothing for 15 seconds |
| Connected again                               | The time since the connection was lost                                                      |
| A slow request                                | The reply took over 1 second, with the way there and back                                   |
| A slow opening                                | Over 2 seconds from the start of the load to the first list of chats                        |

```mermaid
flowchart LR
  script["Script in app.html"] -- "localStorage" --> watch["watchPage.ts"]
  watch --> log["PageLog, in the page"]
  client["HelperClient"] -- "slow, closed, back" --> log
  log -- "page.log" --> helper["Helper: checks and writes"]
  helper --> file["helper.log"]
```

- The script in `app.html` listens before anything else is loaded. It keeps up to 20 failures in `localStorage`. The next page that starts takes them over, so a page that could not start is in the log too.
- `PageLog` waits a second and sends what came together. While the helper can't be reached, 20 lines wait at most. A page with nothing to tell sends nothing.
- A line that comes again within a minute goes out once more after it, with a count. A page gets 60 lines in the log in a minute.

## The lines of the window

```
2026-12-31T23:59:59.120Z found the helper in 812 ms
```

- "shows a problem" has what the window tells the user, and what the failed program said.
- "a page starts to load" with no "the page has loaded" after it is a page that did not get through. Tauri passes on no reason for a failed load, so none is there.
- A crash has its place in the code.

## The report

"Report" in the settings, under "About", shows one text for someone who looks into a problem, and saves it as a file. `jdesk report` prints the same when no page opens:

```bash
JDESK_INSTANCE=daily ~/.local/bin/jdesk report > report.txt
```

- It has the versions of jdesk, its window, Windows, WSL, Linux, Node and the agents, what [`jdesk status`](operations.md#running-the-helper) says, the settings, the newest crashes, and the last 200 KB of each log.
- The log of the task that starts WSL is in it too, when the [background](operations.md#running-in-the-background) is on.
- It works when the helper doesn't run or doesn't answer. What only the helper knows is then missing.
- `report.rs` writes it. Lines that an older jdesk wrote are left out, because they can name folders.

## What is left out

A log can be shown to someone who looks into a problem. So no log names a chat, a file or a folder of the user's.

- **Errors of the helper** go through `log_words.rs`. A file in the data folder is named by its folder there, and any other is "a file outside the data folder". The words of an agent, the output of a program and the values that an error quotes are left out. The trace of the chat has the words of the agent.
- **The home folder** is `~` in every line, and the user's name is left out.
- **The lines of a page** are made of listed words. `page_log.rs` in `jdesk-core` has them, with the types of errors and what browsers say themselves. A page has no field for a text of its own. The helper refuses a line that names anything but one of jdesk's own files.
- **The window** leaves out addresses, because one can sign a browser in, and the names of users in a path.
- **The page of an artefact** has another address and no sign-in, so it can't use `page.log`.
