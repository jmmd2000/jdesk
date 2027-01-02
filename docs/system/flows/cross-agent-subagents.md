---
title: Subagents in other agents
tags: [ai_made, jdesk, docs]
---

# Subagents in other agents

How a chat in one agent has another agent do a part of its work. The user asks for it in plain words, such as "have Codex review this too". The subagent is a chat of its own in the same folder. It is called a child here, and the chat that started it is its parent.

## The steps

```mermaid
sequenceDiagram
  participant Parent as Parent's agent
  participant Server as jdesk's MCP server
  participant Places
  participant Child as Child's agent
  Note over Parent: session/new came with the server and a token
  Parent->>Server: start_subagent, with an agent, a title, a prompt and optional model and effort
  Server->>Server: check the turn, the count, the options and the folder
  Server-->>Parent: the child's ID
  Server->>Places: a place for the child
  Places-->>Child: start, and send the prompt
  Parent->>Server: wait_for_subagents, with the IDs
  Child-->>Server: the turn has ended
  Server-->>Parent: the answers
  Server->>Child: sleep
```

1. **The hand-over.** A chat that is no child gets the server `jdesk` in `session/new`, `session/resume` or `session/fork`, beside the [user's servers](../mcp-servers.md). The token in its header names the chat. [Auth and security](../auth-and-security.md#jdesks-own-mcp-server) has the checks.
2. **The start** writes the child's chat, segment and waiting prompt in one write and returns. So several can be started in one go and run at the same time.
3. **The wait** returns once every child that it names is done, or after 150 seconds with how each is getting on. The agent then calls it again. It also works in a later turn.
4. **The end.** The child goes to sleep as soon as its first turn has ended. Its chat is kept, and the user can go on with it.

`crates/jdesk-core/src/subagent_tools.rs` has the tools and every text that the agent reads. `crates/jdesk/src/api/mcp.rs` is the server, and `crates/jdesk/src/chats/children.rs` does the work.

## The time that a call may take

No agent lets one call run for as long as a subagent may work:

| Agent                 | With no answer yet | With an open stream that says nothing |
| --------------------- | ------------------ | ------------------------------------- |
| Claude Code 2.1.355   | 60 seconds         | 300 seconds                           |
| Codex 0.180.0         | 300 seconds        | 300 seconds                           |
| Antigravity CLI 1.6.7 | 180 seconds        | 180 seconds                           |

So a wait lasts 150 seconds in every agent, and its answer is an event stream that opens at once. Claude and Codex send several calls at the same time, and Antigravity sends one after the other.

In the mode that asks first, an agent asks the user before each start. Claude and Antigravity ask before each wait too, and jdesk allows that one by itself. Codex doesn't ask, because the wait is marked as one that only reads.

jdesk allows a call when all of this is true. Any other request goes to the user, also one for `start_subagent` and all that a child asks.

- The request names the server `jdesk` and the tool `wait_for_subagents`, in the way of its agent.
- The chat has a token for jdesk's server, and its agent has no other server with that name. A config of the agent that can't be read counts as one that may have it.
- The request has an option that allows one call only.

The approval is in the record with `allowed_by` in its `extra`, and the interface doesn't draw it.

## The rules for a start

A start that breaks one gives the agent a sentence that says so, and nothing is saved.

- A turn of the parent is open and is not being cancelled.
- The turn has started fewer than four children. One that failed counts.
- The parent is no child itself.
- The agent is another one than the parent's, and it is on this PC.
- The model is one that the agent offers. With none, the agent uses its own.
- An effort level must be one that the selected model offers. The tool lists levels advertised by the adapter. If the levels are unknown until the session opens, the helper checks them then. A refused level leaves a failed child and the prompt stays unsent.
- The [folder is trusted](../auth-and-security.md#trusted-folders) for the child's agent. The question can't be asked from here, so the sentence tells the agent to have the user start a chat with that agent in the folder.
- "Subagents in other agents" is on in the settings. It counts at once, also for a parent that has the server.

## The effort of a child

`start_subagent` takes an optional `effort`. If it is left out, the helper applies the selected model's recommended level when the adapter advertises one. Otherwise, the agent uses its own setting. Codex and Claude supply per-model levels and recommendations in their ACP AIR extension. Selecting an effort uses the session that is already open for the child.

The chat keeps its level when it goes on. The model and level appear together in the card, list, map and chat header. For a subagent that runs inside its parent's agent, the record only has a level when the agent reports one.

## The mode of a child

`child_mode` gives the child the parent's mode, by its [shared name](../agents.md#modes). It gives the mode that asks first when the child's agent has no such mode, or has one that asks less. Antigravity's "Accept edits" and "Auto" also write outside the folder, so a child in Antigravity gets them from no other agent.

## Places

A child takes one of the [places](../architecture.md#chats-that-are-awake) of the chats that are awake. A parent does little but wait for its children, so it shares its place with one child that works. The others need a place of their own.

```mermaid
flowchart TD
  child[A child needs a place] --> sibling{Does another child of its parent work?}
  sibling -- no --> shares[It shares the parent's place]
  sibling -- yes --> free{Is there a free place?}
  free -- yes --> takes[It takes it]
  free -- no --> waits["It waits, with its prompt held as no_place"]
  waits -- "a place is free, or the other child is done" --> sibling
```

- However many parents hold every place, each has one child that can run. So the limit never blocks a parent for good. At worst, twice as many agents run as there are places.
- A child that waits puts an idle chat to sleep, as any other start does, and never its own parent.
- With too little memory a child fails at once with that reason. It doesn't wait, because the parent may hold the memory.

## The end of a child

| What happened                   | `chat.child.status` | What the parent reads                        |
| ------------------------------- | ------------------- | -------------------------------------------- |
| It answered                     | `ended`             | The last reply of its first turn             |
| The user refused what it asked  | `ended`             | The reply, or that it stopped early for that |
| The turn failed, as at a limit  | `failed`            | The agent's own words                        |
| Its agent did not start         | `failed`            | The reason                                   |
| The user stopped it             | `cancelled`         | That the user stopped it                     |
| Its agent or the helper stopped | `cut_short`         | That its agent stopped                       |
| The parent's turn was cancelled | `cancelled`         | Nothing, because its turn is over            |

A cancel of the parent's turn ends the children of that turn, also those that wait for a place. A turn that ends in any other way leaves them at work.

What a child asks shows in its parent. See [Children in other agents](../interface.md#children-in-other-agents). Its tokens count for its own chat and for the plan of its own agent.

## A child in the rest of jdesk

- **Introduction.** A child gets the same [introduction](../agents.md#the-introduction) as any chat, with an artefacts folder of its own. Its artefacts show in its own chat and in the gallery, and not in the parent's panel.
- **Staying awake.** A child that works keeps the PC awake, as any chat does. While it waits for the user, its parent doesn't count as working either.
- **Alerts.** Only what a child asks becomes an [alert](../alerts.md), with the parent's title on it.
- **Summaries.** An automatic summary leaves a child out, because its answer is in the parent. One can still be written by hand.
- **The MCP panel** leaves out jdesk's own server and the calls to it.
