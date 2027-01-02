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
  start[The window opens with a waiting page] --> session[Hold a WSL session]
  session --> version{Is the helper in WSL, and as new as the window?}
  version -- no --> setup[Set it up]
  setup -- done --> ask
  setup -- stopped --> problem
  version -- yes --> ask["wsl.exe runs jdesk open, which starts the helper"]
  ask -- an address --> reach{Does the port answer in Windows?}
  ask -- no answer yet --> task[Start the Windows task, if there is one]
  task --> again["jdesk open, each second for a minute"]
  again -- an address --> reach
  reach -- yes --> page[Open the start address, which signs in]
  ask -- anything else --> problem[A page with the problem and what to run]
  again -- none --> problem
  reach -- not in 30 tries --> problem
```

- The window looks for the daily instance in WSL's default distribution, at `~/.local/bin/jdesk`.
- The window keeps one hidden `wsl.exe` that runs `cat`, for as long as it is open. WSL stops a distro 15 seconds after its last session, so the helper and its chats go on while the window is open. Windows closes the pipe to `cat` when the window ends in any way, and both programs then end.
- With the [background](operations.md#running-in-the-background) on, the Windows task `jdesk helper` keeps WSL running after the window has closed.
- `jdesk open` starts the service when the helper doesn't run.
- A second start of the program brings the open window to the front.

| Problem                                                     | What the page says to run                        |
| ----------------------------------------------------------- | ------------------------------------------------ |
| WSL is not installed                                        | `wsl --install`                                  |
| WSL has no distro                                           | `wsl --install`                                  |
| WSL fails, or gives no answer in 60 seconds                 | `wsl --status`                                   |
| The program is not there, and the window carries no archive | The address of the README's steps                |
| The service does not start                                  | `journalctl --user -u jdesk.service -n 50`       |
| The address is not the helper's own                         | The same, for a window and helper of one version |
| Windows can't reach the port                                | `JDESK_INSTANCE=daily jdesk status`              |

## Setup

The window's installer carries `jdesk-linux-x64.tar.gz` of the same release. When the helper isn't in WSL, or is older than the window, the window sets it up by itself. A helper that is as new or newer stays. `setup.rs` compares the output of `jdesk --version` with the window's own version.

```mermaid
sequenceDiagram
  participant Window
  participant WSL as wsl.exe
  participant Install as the install script
  Window->>WSL: the archive, through the input of tar
  Window->>WSL: run the script install of the archive
  WSL->>Install: start
  Install-->>Window: "==> Check", "==> Fetch", "==> Install"
  Install-->>Window: an exit code
  Window->>WSL: jdesk open
```

- **The script** is the one that a terminal runs, so both ways install the same.
- **The archive** goes in through the input, so WSL needs no Windows drive for it. It is unpacked in `~/.cache/jdesk-setup`, which is deleted at the end.
- **Node** can come from a version manager, which only a login shell knows. With no terminal, the script takes the `PATH` that `jdesk login-path` reads from the login shell.
- **The page** is `setup.html`. A step changes only what comes after the `#` of its address.
- **A stop** gives an exit code of its own, and each has a page. After "Try again" the setup starts from the first step. It fetches the adapters again only when they are not in place yet.
- **An update that stops** also offers "Open without updating".
- **Five minutes with nothing printed** end the setup.

| Code      | Why it stopped                   |
| --------- | -------------------------------- |
| 11        | systemd is off                   |
| 12        | There is no Node                 |
| 13        | Node is too old                  |
| 14        | WSL can't start Windows programs |
| 15        | npm didn't send the adapters     |
| 16        | A chat works                     |
| Any other | The page shows the last lines    |

## Uninstall

`nsis/hooks.nsh` adds a question to the uninstaller: whether to remove jdesk from WSL too. A yes runs `jdesk uninstall`, which keeps the chats and the backups. It asks only when `~/.local/bin/jdesk` is there.

An update must not ask. Tauri's installer can run the uninstaller of the old version first, and does so without its `/UPDATE` flag when the user starts it by hand. It runs `uninstall.exe` where it is. When the user uninstalls jdesk, the uninstaller first copies itself to a temporary folder under another name. So a program named `uninstall.exe` leaves WSL alone. A silent uninstall does too.

## Links

`links.rs` decides what each address does. The helper's own address opens in the window, any other web address in the default browser, and the rest nowhere. A request to open a helper link in a new window, such as a Ctrl-click, opens it in the current window. [Auth and security](auth-and-security.md#the-window) has the rules.

## Links to a chat

A click on an [alert](alerts.md) opens `jdesk://open/chat/<id>`, or `jdesk://open/desk`. The window's installer registers links that start with `jdesk:` for the current Windows user, and its uninstaller takes them away.

```mermaid
flowchart TD
  link[Windows starts the program with the link] --> read{The Desk or a chat?}
  read -- no --> front[Only bring the window to the front]
  read -- yes --> open{Does the window show the interface?}
  open -- yes --> fragment["Add #open=/chat/<id> to the address"]
  open -- no --> start["Find the helper, then open the start address with &to=/chat/<id>"]
```

With the interface open, only the fragment of the address changes. The page goes to the chat by itself and keeps what is typed in it.

## Look

- The title bar is light or dark with Windows, as the interface is. The title is the page's own.
- Size, place and whether the window fills the screen are kept in `%APPDATA%\dev.jdesk.desktop`.
- Ctrl with `+`, `-` and `0` changes the size of the text.
- `icons/icon.ico` is made from `ui/static/icon-512.png` with `cargo tauri icon`.
- The taskbar icon has the number of chats that wait for an answer, up to 9 and then "9+". The window reads it from the page's title, as in `(2) Desk · jdesk`, each time the title changes. The pictures are `icons/count-*.png`.

## Modules

| File          | Job                                                                           |
| ------------- | ----------------------------------------------------------------------------- |
| `main.rs`     | The window and its events. The only file that uses Tauri                      |
| `connect.rs`  | Finds the helper, starts it and gets an address                               |
| `address.rs`  | Reads the start address and refuses any other                                 |
| `links.rs`    | What each address does                                                        |
| `log.rs`      | [`window.log`](logs.md#the-lines-of-the-window)                               |
| `place.rs`    | Reads a link to the Desk or to a chat                                         |
| `count.rs`    | Reads the number of chats that wait from a title                              |
| `setup.rs`    | Compares the versions, and puts the helper in WSL                             |
| `problem.rs`  | Each problem, with what to run                                                |
| `computer.rs` | Runs a program of Windows with no terminal and a time limit, and tries a port |
| `pages/`      | The waiting page, the setup page and the problem page                         |

[Operations](operations.md#the-window) says how to build, install and remove it.
