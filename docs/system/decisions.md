---
title: Decisions
tags: [ai_made, jdesk, docs]
---

# Decisions

Why jdesk is built the way it is. Each entry names what was chosen and what was turned down.

## The helper is a service that stays up

A chat keeps working when every window is closed, and a phone can join a chat the desktop started. So the helper is a long-running service, and the interface is a client of it.

Turned down: a desktop window that owns the agents. Closing it would end every chat.

## The window shows the helper's page

The Windows window is a Tauri program that opens the helper's address. The page is the same as in a browser, and a new build of the interface needs no new window. Tauri uses the web view that Windows already has.

Turned down:

- A window that carries the interface's files. The page would come from another origin than the API, and the two could be of different versions.
- Electron, which brings a browser of its own.
- The browser's "install as app". It can't start the helper or sign in by itself.

## A click on an alert opens a link

An alert has a link, and Windows opens it with no help from jdesk. That works from the notification centre too, hours later and after a restart. The link is one of the window's own when the window is installed, and the interface's address otherwise.

Turned down:

- Only the interface's address. It opens a browser even while the window is open.
- A PowerShell process that waits for the click and tells the helper. One would stay for each alert, and a click in the notification centre would do nothing once it has ended.
- A COM server that Windows starts at a click. It needs a class of its own in the registry, and a program to install for those who use a browser.
- A command that the page or the helper sends to the window. The page may call no command, and a closed window would hear nothing.
- Loading the chat's address in the window. A message that is half typed would be lost.

## The window holds a WSL session

A helper runs only while its WSL distro does, and WSL stops a distro soon after its last session. So the window holds one for as long as it is open, and closing it can end the chats when nothing else keeps WSL up.

Turned down: only the Windows task. It would have to be there for everyone, and it is a change to Windows that a user may not want.

## Rust for the helper

The helper starts and watches processes, holds a database and serves a WebSocket, and it must stay up for days. The Agent Client Protocol has an official Rust crate.

Turned down: TypeScript, which would have shared types with the interface. The types are generated from the Rust ones instead.

## A static SvelteKit interface

The interface is built to files that the helper serves. There is no Node server.

This departs from the usual SvelteKit set-up with a Node adapter and a sign-in library. jdesk has one user and one local service, so neither is needed.

## The agents run through ACP

Each agent is driven through the Agent Client Protocol, not through a terminal pane and not by reading the agent's own chat files. The vendors call those files internal, and three parsers of three private formats would break with each release.

## jdesk keeps its own record

An agent's updates are turned into rows in jdesk's own tables, and the interface reads only those. A chat stays readable after an agent changes its formats or is removed.

Turned down: storing the raw protocol updates as the record. Old chats would only draw while the code still read last year's shapes.

## SQLite

The helper is a local service for one user, so the record is a SQLite file.

Turned down: Postgres, which would be one more service to start and keep running on the PC.

## Axum for the web server

Axum has the WebSocket, comes from the makers of the async runtime the helper already uses, and works with `tower-http`, which serves the interface's files.

Turned down: a WebSocket crate alone. The helper also serves files, a sign-in and a health route.

## The API's types come from Rust

`ts-rs` turns each Rust type into the TypeScript type that `serde` would send, with its comments.

Turned down: a JSON Schema from Rust and TypeScript from that. It is two steps and two tools for the same types.

## Each agent runs in a systemd scope

A scope is a Linux control group. Stopping it ends every process the agent started, also one that has left the agent's process group. `systemd-run --scope` starts the agent as the helper's own child, so its pipes and its exit code come straight to the helper, and it works from a user service with no terminal.

Turned down:

- A process group. A command that starts its own session is not in it.
- The D-Bus call that makes a scope for a process that already runs. It needs a D-Bus library, and the agent could start a process before it is in its scope.

## The trace is read before the ACP crate

The `agent-client-protocol` crate gives requests their IDs and joins replies to them. It drops a kind of update and a field that it has no type for. So the helper hides the tokens of the MCP servers in each raw line, reads the line for the record, and passes the same line to the crate.

Turned down: a client without the crate. It would do again what the official crate does.

## Patches name fields as text

A patch is a table, an ID and a map of fields. The writer refuses a field the table does not have, and reads each row back into its Rust type before it keeps the write.

Turned down: a patch type for each table with every field optional. It would list each column a third time, and a field that can be null would need two layers of "maybe".

## The queue is part of the chat's row

A client reads the waiting prompts in `chat.queue`. A prompt taken out of the queue is gone from the next copy of the row, so a client that was away needs no mark that says so.

Turned down: a row for each waiting prompt. A deleted row leaves nothing for `changes.since` to send, so a removed prompt would have to stay as a row of its own.

## Diffs come from what the agent sends

The helper makes each diff from the text before and after that the agent gives with a tool call. It uses the `similar` crate, which needs no other crate and has an Apache licence.

Turned down: comparing the files on the disk. Two chats and the user can change one file at the same time, and the helper could not tell whose change it saw.

## The file system tells of new artefacts

The `notify` crate passes on Linux's own events for the artefacts folders. An event only says which chat's folder to look through, so a lost event costs nothing but time.

Turned down: looking through every folder on a timer. Most chats never change again.

## Zstandard for the traces

A trace repeats itself, so it compresses well. Zstandard files can be joined end to end, so a chat that wakes again adds to its trace without unpacking it. The `zstd` crate wraps the reference library. Both have a BSD licence.

Turned down: gzip, which is slower for the same size.

## An unknown tool status counts as an end

ACP lists four statuses for a tool call, and an agent may send others. A status that is not known ends the call. The next update with a known status opens it again.

Turned down: counting it as running. A turn with a tool call that never ends could not be marked as stalled.

## The background is a switch, and off

An install leaves Windows as it is. A user who wants chats to go on with no window open turns one switch on. A Windows task then starts WSL at sign-in and keeps it running, and `jdesk hold`, inside that session, starts the service.

Turned down: `vmIdleTimeout` in `.wslconfig`. It counts only once no distro runs, so a held session makes it needless, and it changes every distro of the user.

Turned down: enabling the service so systemd starts it at boot. It would start before the session's variables are known, and the agents could not run Windows programs.

## A script with no window keeps WSL running

The Windows task runs `start-wsl.js` with `wscript.exe`, which comes with Windows and has no window. The script starts `wsl.exe` with the documented window style 0, "hidden". Windows then opens no terminal app for it.

Turned down:

- PowerShell with `-WindowStyle Hidden`. Its window opens before PowerShell can hide it, and stays in the taskbar when Windows Terminal is the default. Closing it would end the task.
- `conhost.exe --headless`. Microsoft does not document it, and security tools flag it.
- A task that runs whether or not the user is signed in. It runs outside the user's desktop, so an agent could not open a Windows program there.
- VBScript, which Microsoft is taking out of Windows.

## The installer is part of the program

`jdesk install` keeps a record of its changes and reverses them. Rust gives those steps types, lints and tests like the rest of the helper.

Turned down: a shell script. It is shorter for running commands, but the reversal would be harder to test.

## jdesk hands over the MCP servers that an agent lacks

Each agent takes MCP servers with the request that opens a session. So one list serves all three, a server with a header of any kind works in each, and no file of an agent is changed.

Turned down: adding each server with the agent's own command. Codex has no option for a header with Basic auth, and Antigravity takes a token only on its command line.

## A file for the MCP servers

Their tokens have to be readable, because an agent gets them as they are. A file of its own keeps them out of the database, and so out of its backups.

Turned down: the servers in a table and the tokens in a file. One list in two places can fall out of step.

## A server of an agent is read, not copied

A server that is set up in one agent can be used in the others with a switch. jdesk keeps its name and reads the rest from the agent's config at each start of a chat. So a new key counts at once, and jdesk holds no second copy of it. No agent is the one to start from.

Turned down: a button that copies a server to jdesk's list. The copy falls out of step with the agent's config.

## A rebuilt chat is made in a database of its own

`jdesk rebuild` makes the new rows in a scratch database and then puts them in the place of the old ones in one write. So a rebuild that fails changes nothing, and the live chats wait only for that one write.

Turned down: deleting the rows and making them again in place. A failure half way would leave the chat with a part of its rows.
