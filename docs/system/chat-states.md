---
title: Chat states
tags: [ai_made, jdesk, docs]
---

# Chat states

A chat is moved by one function, `step`, in `crates/jdesk-core/src/chat/`. It takes the chat's state, an event, the time and the limits. It gives a new state and a list of effects. It reads no clock and does no input or output, so a test can put a chat in any state and see what comes back.

The task of each chat calls it. [One turn](flows/one-turn.md) shows the way from a prompt to a reply.

An event that a caller sent can be refused. A refused event changes nothing, and the caller gets the reason.

## Phases

```mermaid
stateDiagram-v2
  [*] --> Asleep
  Asleep --> Starting: start asked
  Starting --> Idle: agent ready
  Starting --> Asleep: failed, exited or took 60 s
  Idle --> Running: prompt sent, or the agent starts by itself
  Running --> Idle: turn ended
  Running --> Stopping: cancel asked
  Stopping --> Idle: turn ended
  Stopping --> Asleep: agent exited, or ignored the cancel
  Idle --> Asleep: sleep asked, agent exited, or background command cancelled
  Running --> Asleep: agent exited
```

| Phase      | Meaning                                                     |
| ---------- | ----------------------------------------------------------- |
| `Asleep`   | The chat has no agent process                               |
| `Starting` | The agent's process has been asked for and is not ready yet |
| `Idle`     | The agent waits for a prompt                                |
| `Running`  | A turn is open                                              |
| `Stopping` | A turn is open and its cancel has been asked for            |

A turn is open exactly in `Running` and `Stopping`.

A chat is **working** when it starts for a prompt that waits, has a turn or an open request, has a busy scope, or has a subagent at work. A working chat can't be put to sleep.

A step that changes what others need to know ends with a report. `chat.state` holds the part the interface reads: `idle`, `working`, `stopping`, `approval` or `question`. A chat that is asleep is `idle` too, because the next prompt wakes it, unless a question stands.

The scope is the group of processes that the chat's agent started. It is busy while it holds a process that is neither the agent nor one of its MCP servers, such as a command left running in the background. The processes that are there when the agent first tells of a tool call count as its own, because a server may still be starting when the first turn begins.

A subagent can outlive its turn too, and it is no process of its own. The chat works until the agent says that it is done, or until a cancel.

## Starting and stopping

- A start is taken only while the chat is asleep. It raises the chat's process number. An event about an older process is dropped, and so is any event about a process while the chat is asleep.
- The agent is ready once its session is open and has the chat's mode, model and effort. Then the first waiting prompt goes out. An agent that refuses the mode has failed to start, so no prompt goes out in another one.
- A start that fails, or takes 60 seconds from the first tick after the process was started, leaves its reason on the chat. The next start clears it.
- Sleep is taken only while the chat is idle and not working.
- A chat that is archived or deleted goes to sleep first, and does nothing until that is done. One that works refuses both.

**A session that is gone.** An agent may no longer have the session of a chat that wakes. The chat then goes on in a new segment with a new session. The first prompt there goes out after a text with what was said last: the chat's newest summary, and the user's and the agent's messages up to 32 KB in all and 8 KB each, with secrets hidden. A [handover](flows/handover.md) to another agent sends the same, once the user has seen it. The text has a message of its own in the thread, with the role `handover`. `segment.handover_pending` is true until it has gone out. An agent that crashes as it wakes keeps its session, because it has to answer once more after the error.

**Clean-up** follows every way to `Asleep`. Each row of the chat still marked as running is marked as cut short, and each open request as cancelled. The scope is ended, by the number of the process it belongs to. Waiting prompts are held.

When a write fails, the task ends the agent and gives the chat's place back all the same. The rows it could not write are put right when the helper next starts.

When the task itself panics, the supervisor does the clean-up. It ends the chat's scope, marks what ran as cut short, gives the place back and leaves the reason in `chat.last_error`. The next request gives the chat a new task.

### A start ahead of a prompt

An agent takes seconds to start, and Claude connects to its MCP servers after that. So the interface asks for the agent at the first letter that the user types. By the time the prompt is sent, the agent is often ready.

- **Nothing shows.** With nothing in the queue, a chat in `Starting` is `idle` and not working. It can be put to sleep, so another chat that needs its place gets it. A start that fails then leaves no reason and no alert, because the prompt starts the agent again.
- **It costs no tokens,** because no prompt goes out.
- **It ends soon.** The chat goes to sleep two minutes after the last sign of typing, or after the time in the settings when that is shorter.
- **It is checked as any start is:** the folder has to be allowed, and it needs a place and the memory. A chat that works never makes way.
- **A chat from outside** is left alone until jdesk has gone on with it once.

A new chat is not there yet when its agent starts. `chat.prepare` makes one with the origin `prepared`, which no list has. `chat.start` with the same folder, agent, model, effort level and mode takes that chat, and its origin becomes `jdesk`. Any other choice makes a new chat. There is one prepared chat at most. It is deleted when its agent ends, when another is prepared, and at the next start of the helper.

Antigravity lists every session it ever opened, also one with no prompt. So a new chat with it is not prepared. `keeps_unused_sessions` says so.

## Prompts and turns

A turn is one of four kinds. A `prompt` turn starts when a prompt is sent. An `answer` turn starts when the answer to a [question that stands](#requests) is sent. A `late` turn starts when the agent works by itself, as when a background command it waited for has finished. A `summary` turn is from an older version, which had the chat's agent write a [summary](#summaries).

- A prompt goes to the end of the queue. The first one is sent when the chat is idle and the queue is not held. Its message is saved before it goes to the agent.
- A turn that does not end well holds the queue, and so does an agent that stops. The prompts then wait until the user releases them. Prompts left in the queue by an earlier run of the helper wait too.
- `chat.queue_held` says that the queue is held, and `chat.queue_held_reason` says why: `turn_failed`, `cancelled`, `start_failed`, `agent_stopped`, `open_elsewhere` or `no_place`. The last one is for a [subagent in another agent](flows/cross-agent-subagents.md#places) that waits for a place, and the helper releases that queue by itself. A prompt that comes while a cancel is under way waits too. The chat's `state` is then `stopping`, and the queue is held as `cancelled` once the turn has ended.
- In a [session that another program can have open](flows/outside-chats.md#a-prompt), a prompt that is next asks for a look at the session. It goes out after `SessionClear`, and `SessionTaken` holds the queue, answers too. Each look is for one prompt. The chat's `state` is `working` meanwhile.
- A waiting prompt can be taken out of the queue. With none left, the queue is no longer held.
- The mode, the model and the effort on the chat's row follow what the agent says is chosen. What a session opens with does not count, because the chat's own choices are set after that.
- With no turn open, a message, a thought, a new tool call or a new subagent opens a late turn. Nothing else does. An update to a tool call belongs to a call from an earlier turn, and is written on that call's row.
- A tool call still running when its turn ends is remembered, because a background command may end long after. It is forgotten when the scope stops being busy. After a cancel nothing is remembered: such a call is marked as cancelled.

### A message for the turn that runs

A prompt can be meant for the turn that runs. It goes in when the agent has a way to take it, which [Agents](agents.md#a-message-into-a-turn) tells for each. In every other case it waits in the queue like any other prompt.

```mermaid
stateDiagram-v2
  [*] --> Queue: saved
  Queue --> Asked: a turn runs and the agent takes messages
  Asked --> Accepted: the agent has it
  Asked --> Queue: refused, or not sent
  Accepted --> Thread: the agent starts its next step, or the turn ends well
  Accepted --> Queue: any other end of the turn, or the agent stops
  Queue --> Thread: sent as a prompt of its own
```

The message stays in the queue until the agent has surely taken it, with `goes_in` set. So nothing that goes wrong before that can lose it, and nothing sends it twice.

- **Accepted is not taken.** The agent takes the message at its next step. A turn that is cancelled before that leaves it out.
- **The next step** is a message of the main agent with another ID, or whatever it does after one of its tool calls has ended. The message gets its place in the thread just before that. What a subagent does is no step.
- **An open request.** An agent can keep a message that comes while a request waits until it has finished its present work. The next step then counts only after the agent's mark for the end of that work.
- **The end of the turn.** With `end_turn`, the agent has taken what it accepted. After any other end the message stays in the queue, which is held or goes on by the rules above.
- **A turn that ends before the agent has answered.** No prompt goes out until the answer is there. A message that was accepted belongs to the turn that has ended, and one that was refused is the next prompt. With no answer after 10 s the queue is held, because sending the message again could be a second time. The answer to a question that stands goes out then, before the message.
- **A command.** A prompt that starts with `/` is never handed to a turn, because an agent knows a command only as the start of a prompt.
- **A shared session** is looked at first. While another program has it open, the message waits.
- **Taking it back.** A message that was handed over can't be removed from the queue.

The message is a row like that of any prompt, with the ID of the prompt and `-message`. Its turn is the one that it went into. The lines of the trace and `PromptSubmitted` with `into_turn` are enough to make it again.

### The end of a turn

| End of a turn                                                        | Status      | Holds the queue |
| -------------------------------------------------------------------- | ----------- | --------------- |
| The reply to the prompt says `end_turn`                              | `ended`     | No              |
| The reply says `cancelled`, and no cancel was asked for              | `ended`     | No              |
| The reply gives another reason, or an error                          | `failed`    | Yes             |
| The agent marks the end of a late turn                               | `ended`     | No              |
| A late turn is silent for 10 s, for an agent that sends no such mark | `ended`     | No              |
| A late turn has no news for the stall time, even with a tool running | `ended`     | No              |
| Any end after a cancel                                               | `cancelled` | Yes             |
| The agent exits                                                      | `cut_short` | Yes             |

An agent may stop with `cancelled` when the user refuses a tool call. The turn's row keeps the reason.

A child is cancelled with the turn that started it. One whose agent is still starting has no turn yet, so its prompt is held as `cancelled` and never goes out.

A turn with an open request does not end by silence. A prompt turn ends only with the reply to its prompt, and the agent's mark ends only a late turn. An agent may send its mark at the end of every turn, just before the reply.

## Summaries

A summary is written beside the chat, from the chat's record. The chat gets no turn, and its agent is not woken. So a chat that sleeps, that is archived or that came from outside can have one too.

```mermaid
flowchart TD
  write["summary.write"] --> queue[The list of chats to sum up]
  sleep[A chat goes to sleep] --> automatic{"Automatic, and a new turn?"}
  automatic -- yes --> queue
  queue --> text["The chat's text, with its secrets hidden"]
  text --> long{Too long for one prompt?}
  long -- no --> model["The summary model, in a session of its own"]
  long -- yes --> parts[Each part, then the summaries of the parts]
  parts --> model
  model --> row[A summary row]
```

- **The text** has what the user and the agent said, and one line for each tool call, with no output. What a subagent said and did is left out. `chat_parts` in `crates/jdesk-core/src/summary.rs` writes it.
- **The whole chat is read each time,** and never an earlier summary. A chat of over 300 KB is read in parts. `summary.parts` says in how many.
- **The model** is the one in the settings, and is Claude's Haiku at first. It gets the effort level `low` when it has one. [Agents](agents.md#writing-a-text) has what its session leaves out.
- **One at a time.** The others wait. The session takes a place among the chats that are awake, and an idle chat goes to sleep for it. With every place taken by a chat that works, it waits for up to 10 minutes.
- **A failure** leaves no summary. `summary.work` gives the reason until the next try. So does a model that stops before the end of its text.

With "Automatic" on in the settings, a chat is summed up when it goes to sleep, when a turn has ended since its last summary. `chat.auto_summary_turn_id` keeps the turn that it was last tried for, so no turn is tried twice. The only other prompt that the helper sends by itself is the one that [asks for a plan's figures](agents.md#asking-for-the-figures).

An older version had the chat's agent write the summary, in a turn of the kind `summary`. Such turns stay in the thread, and a rebuild makes them again.

### The summary of a project

A project has one summary, made from the newest summary of each of its chats. It is always made from those, and never from its own earlier text.

- **Decided and Left** stay in the words of each chat's summary, with the chat they are from.
- **Done** is shortened by the summary model. With one chat there is nothing to shorten, and no prompt is sent.
- A chat's summary without the three headings goes under Done as a whole.
- A chat that a turn of another chat started is left out, because its work is in the other one.
- A chat from outside that was only read in the background is left out until it is opened, or summed up by itself. A project can have hundreds of them.

`project.updateSummary` first sums up each chat with a turn since its last summary. With "Automatic" on, `project.summary` has the project's summary made again when a chat has another summary by now. It tries that once for the same summaries.

`project_summary` holds one row for each project, and a new summary replaces it. Deleting a chat deletes the summary that has its words. The next one is made without that chat.

A new chat can start with the summary of its project. It goes to the agent in front of the first prompt, and has a message with the role `handover`. `segment.handover_text` keeps it until then.

## Requests

A request is an approval or a question.

- A request while a turn runs waits for the user. With no turn open, it opens a late turn first.
- A request while the chat is starting or stopping is answered as cancelled at once. While starting there is no turn, so it gets no row.
- A request for jdesk's own [wait for subagents](flows/cross-agent-subagents.md#the-time-that-a-call-may-take) is allowed at once. It gets a row and tells nobody.
- The first answer to a request wins. A second one is refused, and so is an answer of the wrong kind.
- The end of a turn answers its open requests as cancelled.

**A question that stands.** An agent can ask with a tool of its own, and then there is no request to reply to. Antigravity does. The question has a row like any other, with a null `request_id`, and it stands until it is closed:

| Event                                      | The question        | Sent to the agent                             |
| ------------------------------------------ | ------------------- | --------------------------------------------- |
| The user answers it                        | Has the answer      | The answer in plain words, as the next prompt |
| The user declines it                       | Closes as cancelled | Nothing                                       |
| A prompt that the user typed goes out      | Closes as cancelled | That prompt                                   |
| A cancel, of its turn or with no turn open | Closes as cancelled | Nothing                                       |

- It outlives its turn, a sleep of the chat and a restart of the helper. `chat.state` is `question` all that time, also while the chat is asleep. It doesn't keep the chat awake.
- The answer has a line for each question, such as `Which bed? South`. It goes before every prompt in the queue and is never held. An answer that comes while the turn still runs waits for its end, and `chat.queue` leaves it out.
- The turn that the answer opens has the kind `answer`. Its message is in the record, and the interface shows it on the line of the question only.

## Cancel

```mermaid
flowchart LR
  asked[Cancel asked] --> sent["Open requests answered as cancelled, session/cancel sent"]
  sent -- 10 s --> closed[Agent's input closed]
  closed -- 5 s --> cleaned[Clean-up]
```

The turn's end or the agent's exit stops the steps early. The turn's row keeps the step that ended it.

A late turn of an agent that sends no end mark has nothing to report its end. After the first 10 s it is closed as cancelled, unless a tool call still runs.

A cancel names what it is for: a turn by its ID, or the work left in the background. It is refused when that no longer runs, because the chat may have moved on to a waiting prompt.

A cancel of background work is taken only when no turn is open and a command or a subagent still runs. It ends the scope, and with it all that runs there and the agent.

## Time

A tick comes once a second with two clocks. The steady clock never jumps, and it stands still while the PC sleeps. The wall clock jumps when the PC wakes. Timers use the steady clock.

A tick does the first of these that applies:

1. The wall clock has run over a minute further than the steady clock since the last tick: the PC slept. The turn is marked `slept` and goes on, and every timer starts again.
2. A start, a cancel step or a late turn with no news has reached its limit.
3. A prompt turn has had no news for the stall time, with no tool call running and no request open: it is marked `stalled`. The next update clears the mark, and so does the end of the turn.
4. A tool call has run for the long-running time: it is marked `long_running`.

The stall time is `JDESK_STALL_MINUTES`. The long-running time is 15 minutes.

## From a line to a row

```mermaid
flowchart LR
  line[Line from the agent] --> translate["agent: changes"]
  translate --> step["chat: step"]
  step --> recorder["recorder: writes by row"]
  recorder --> writer["jdesk-store: RecordWriter"]
```

1. The agent's `translate` reads the raw JSON. It gives changes to the record, a request, or the end of a prompt. A kind or a field that it does not know never fails.
2. `step` adds the turn the changes belong to, and changes of its own.
3. The recorder finds the row of each change. Pieces of one message that follow each other go in one row. A new row gets the next position in the thread. A tool call is known by its session and the agent's ID for it. An ID that is used again after its call ended gets a new row.
4. `RecordWriter` moves large content into files and writes the rows.

News that has no turn and no row is kept in the segment's `extra`, under `updates`. The newest of each kind stays, as a list of one, because a write merges objects and replaces lists.

Each agent is an implementation of the `Agent` trait. [Agents](agents.md) says what each one does.
