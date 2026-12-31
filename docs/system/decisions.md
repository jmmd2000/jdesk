---
title: Decisions
tags: [ai_made, jdesk, docs]
---

# Decisions

Why jdesk is built the way it is. Each entry names what was chosen and what was turned down.

## The helper is a service that stays up

A chat keeps working when every window is closed, and a phone can join a chat the desktop started. So the helper is a long-running service, and the interface is a client of it.

Turned down: a desktop window that owns the agents. Closing it would end every chat.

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

## A Windows task starts the helper

The task starts WSL at sign-in and keeps it running. `jdesk hold`, inside that session, starts the service.

Turned down: enabling the service so systemd starts it at boot. It would start before the session's variables are known, and the agents could not run Windows programs.

## The installer is part of the program

`jdesk install` edits `.wslconfig`, keeps a record and reverses its own changes. Rust gives those steps types, lints and tests like the rest of the helper.

Turned down: a shell script. It is shorter for running commands, but the edit and its reversal would be harder to test.

## Planning stays out of the repo

The repo is public. The plan, the design notes and the test captures are kept outside it. The docs here describe what is built.
