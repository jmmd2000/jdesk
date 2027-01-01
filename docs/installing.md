# Installing

You need:

- Windows 11 on an x64 PC, with WSL 2 and [systemd turned on](https://learn.microsoft.com/windows/wsl/systemd) in it. The Linux in WSL has to be as new as Ubuntu 22.04.
- Node 22.13 or newer, inside WSL.
- At least one of Claude Code, Codex and Antigravity, inside WSL and signed in. jdesk runs the one that you installed. [Getting started](getting-started.md#requirements) has the links.
- About 600 MB of free disk space, for an install and for each update.

Download `jdesk-window-x64-setup.exe` from the [latest release](https://github.com/jmmd2000/jdesk/releases/latest) and run it. jdesk then opens, puts its helper in WSL and shows each step.

- **The warning:** the installer is not signed, so Windows warns about it. The browser may say that the file isn't commonly downloaded: choose to keep it. At "Windows protected your PC", click "More info", then "Run anyway". When Smart App Control is on, Windows blocks the installer with no way past it. Use [jdesk in a browser](#without-the-window) then.
- **In WSL** it adds the program, a user service, and linger, which starts your services when WSL starts. It fetches the adapters of Claude and Codex from npm, about 30 MB. [Operations](system/operations.md#changes-to-the-pc) lists every change.
- **When something is missing,** such as Node, the page says what to do. "Try again" goes on from there.
- **Backups** stay on the same disk as the chats until you choose a folder on the Settings page. Choose one on another physical disk.
- **With no window open** WSL stops after a while, and the chats with it. For chats that go on, turn on "Keep jdesk running in the background" on the Settings page.

## Updating

Run the newer `jdesk-window-x64-setup.exe`. When Windows asks whether to uninstall the old version first, either answer works. jdesk then updates the helper too. The chats stay, and the database is copied before anything else changes. While a chat is working the update waits, and you can open jdesk without it.

## Uninstalling

In Windows, open Settings, Apps, Installed apps, and uninstall jdesk. It asks whether to remove jdesk from WSL too. The chats and the backups stay in either case.

## Without the window

For jdesk in a browser only, install the helper from a WSL terminal:

```bash
cd "$(mktemp -d)"
curl -fL --remote-name-all https://github.com/jmmd2000/jdesk/releases/latest/download/jdesk-linux-x64.tar.gz{,.sha256}
sha256sum -c jdesk-linux-x64.tar.gz.sha256 && tar -xzf jdesk-linux-x64.tar.gz
```

```bash
jdesk/install --backup 'X:\jdesk backup'
```

`X:\jdesk backup` is a folder on another physical disk from the one that holds WSL. You can leave `--backup` out and choose a folder later. The same steps with a newer release update it. To remove it:

```bash
~/.local/bin/jdesk uninstall
```

## Opening

Open jdesk from the Start menu. Without the window, print a start address, then open it in a browser on the same PC:

```bash
JDESK_INSTANCE=daily ~/.local/bin/jdesk open
```
