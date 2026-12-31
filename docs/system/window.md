---
title: The window
tags: [ai_made, jdesk, docs]
---

# The window

`desktop/` is a small Tauri program for Windows that shows the interface in a window of its own. The helper stays in WSL and serves the interface. The window holds no chat, no token and no copy of the interface, so closing it ends no chat.

It is a crate of its own, outside the workspace, because it builds only with the Rust of Windows.

## Start

```mermaid
flowchart TD
  start[The window opens with a waiting page] --> ask["wsl.exe runs jdesk open"]
  ask -- an address --> reach{Does the port answer in Windows?}
  ask -- no helper runs --> task[Start the Windows task and the service]
  task --> again["jdesk open, each second for a minute"]
  again -- an address --> reach
  reach -- yes --> page[Open the start address, which signs in]
  ask -- anything else --> problem[A page with the problem and what to run]
  again -- none --> problem
  reach -- not in 30 tries --> problem
```

- The window looks for the daily instance in WSL's default distribution, at `~/.local/bin/jdesk`.
- The Windows task `jdesk helper` keeps WSL running after the window has closed. The window starts the task first, and then the service, which a task that already runs doesn't start again.
- A second start of the program brings the open window to the front.

| Problem                                      | What the page says to run                                         |
| -------------------------------------------- | ----------------------------------------------------------------- |
| Windows has no `wsl.exe`                     | `wsl --install`                                                   |
| WSL fails, or gives no answer in 60 seconds  | `wsl --status`                                                    |
| The program or the Windows task is not there | `make install`                                                    |
| The service does not start                   | `journalctl --user -u jdesk.service -n 50`                        |
| The address is not the helper's own          | `make install WINDOW=yes`, for a window and helper of one version |
| Windows can't reach the port                 | `JDESK_INSTANCE=daily jdesk status`                               |

## Links

`links.rs` decides what each address does. The helper's own address opens in the window, any other web address in the default browser, and the rest nowhere. [Auth and security](auth-and-security.md#the-window) has the rules.

## Look

- The title bar is light or dark with Windows, as the interface is. The title is the page's own.
- Size, place and whether the window fills the screen are kept in `%APPDATA%\dev.jdesk.desktop`.
- Ctrl with `+`, `-` and `0` changes the size of the text.
- `icons/icon.ico` is made from `ui/static/icon-512.png` with `cargo tauri icon`.
- The web view has no count on the taskbar icon. The page's title has the number of chats that wait.

## Modules

| File          | Job                                                                           |
| ------------- | ----------------------------------------------------------------------------- |
| `main.rs`     | The window and its events. The only file that uses Tauri                      |
| `connect.rs`  | Finds the helper, starts it and gets an address                               |
| `address.rs`  | Reads the start address and refuses any other                                 |
| `links.rs`    | What each address does                                                        |
| `problem.rs`  | Each problem, with what to run                                                |
| `computer.rs` | Runs a program of Windows with no terminal and a time limit, and tries a port |
| `pages/`      | The waiting page and the problem page                                         |

[Operations](operations.md#the-window) says how to build, install and remove it.
