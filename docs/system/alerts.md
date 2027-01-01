---
title: Alerts and staying awake
tags: [ai_made, jdesk, docs]
---

# Alerts and staying awake

The helper asks two things of Windows. It shows an alert when a chat has news, and it keeps the PC awake while a chat works. Both are scripts in `packaging/windows` that the helper starts with `powershell.exe`, so they work with every window closed. The code is `crates/jdesk/src/windows`.

## Alerts

```mermaid
flowchart TD
  chat["A chat's rules give an Alert effect"] --> news["News, with the chats on screen at that moment"]
  news --> gather["Wait 0.75 seconds, or 3 seconds more just after an alert"]
  gather --> read["Read each chat's row"]
  read --> rules["alert_text in jdesk-core"]
  rules -- nobody has to be told --> none[No alert]
  rules -- a title and a line --> script["show-alert.ps1, with JSON on its input"]
  script --> toast[Windows alert]
```

`crates/jdesk-core/src/alert.rs` has the rules. They run after the wait, on the chat as it is then. The wait is there because a chat's new state is saved just after its news, and an agent names a new chat up to half a second after the turn has ended.

| News                                         | Setting           | Line                                     |
| -------------------------------------------- | ----------------- | ---------------------------------------- |
| An approval or a question that still waits   | Needs an answer   | "Needs approval" or "Has a question"     |
| A turn that ended                            | Finished          | "Finished"                               |
| Work in the background that ended            | Finished          | "Background work finished"               |
| A turn that failed                           | Failed or stalled | "Failed"                                 |
| A turn with no news for the stall time       | Failed or stalled | "Stalled"                                |
| An agent that did not start, or that stopped | Failed or stalled | "Could not start" or "The agent stopped" |

There is no alert for:

- a chat that is on screen in a window with the focus, when the news came or when the alert is due
- a turn that the user cancelled
- a chat from outside that is only read
- a session that belongs to no chat, such as one that writes a summary, because only a chat has rules that give alerts
- an agent that ends because the helper stops.

A chat that another chat started gives an alert only when it needs an answer. The line then names the other chat. It counts as on screen while the other chat is, because its request shows there too.

The first news gets an alert of its own. What comes in the 3 seconds after an alert becomes one alert. For one chat it is about the newest, and for several it names three of them at most. While a question waits, the end of its turn gives no alert.

**On screen.** A page sends `screen.set` with the chat that it shows while its window has the focus, and with null otherwise. It counts until the connection closes.

**Text.** A title comes from an agent and can hold anything. It becomes one line of 80 characters at most, with no control character and no mark that changes the direction of text. It goes to the script as JSON on standard input, and the script puts it in the alert as a text node. No part of it is ever in a command. The log and `jdesk status` leave it out.

**A click.** The script gives the alert a link, and Windows opens it.

| The window                             | Link                                | Opens in                                                              |
| -------------------------------------- | ----------------------------------- | --------------------------------------------------------------------- |
| Installed, and this is the daily copy  | `jdesk://open/chat/<id>`            | [The window](window.md#links-to-a-chat), which starts if it is closed |
| Not installed, or this is another copy | `http://127.0.0.1:<port>/chat/<id>` | The default browser                                                   |

An alert about several chats opens the Desk. The script looks for the window's link in the registry each time, so the window can be installed or removed at any moment.

**Name and icon.** Every alert is off until the user turns it on. The helper registers the app `dev.jdesk.helper` for the current Windows user when the first one is turned on and at each start with one on, and takes it away when the last one is turned off. The development copy leaves the registration alone. An alert without it carries the name Windows PowerShell.

**When they can't be sent.** `jdesk status` has a warning with the reason: `powershell.exe` was not found, the last script failed, or Windows has the alerts turned off. The next alert that works takes it away. There is no warning while every alert is off in the settings. Focus and Do Not Disturb hold an alert back as they do any other, and that is no failure.

## Staying awake

While a chat works and "Keep the PC awake" is on, one copy of `keep-awake.ps1` runs. [Chat states](chat-states.md#phases) says when a chat works. A chat that only waits for an answer does not count here, so the PC may go to sleep before the user is back. Neither does work beside the chats, such as a summary or the reading of older chats. The script tells Windows that the system is in use, so the PC does not go to sleep by itself. The screen may still turn off. A sleep that the user asks for goes ahead.

The helper looks once a second. The script ends when:

- no chat works, or the setting is turned off: the helper closes the script's input
- the helper ends or crashes, or WSL stops: its input closes by itself
- a minute passes with no line on its input: the helper sends one every 20 seconds.

A script that ends early is started again a minute after its last start at the soonest.

## PowerShell

- **Place.** The helper runs `/mnt/c/Windows/System32/WindowsPowerShell/v1.0/powershell.exe`, or the one on the `PATH` when the Windows drives are elsewhere.
- **Session.** It starts with the variables of the WSL session that is open now, as an agent does.
- **Tests.** A test instance runs only the program in `JDESK_FAKE_POWERSHELL`, and has no `powershell.exe` when that is not set. No test can show an alert or keep a PC awake.
