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

A chat is **working** when it is starting, has a turn or an open request, has a busy scope, or has a subagent at work. A working chat can't be put to sleep.

A step that changes what others need to know ends with a report. `chat.state` holds the part the interface reads: `idle`, `working`, `stopping`, `approval` or `question`. A chat that is asleep is `idle` too, because the next prompt wakes it, unless a question stands.

The scope is the group of processes that the chat's agent started. It is busy while it holds a process that is neither the agent nor one of its MCP servers, such as a command left running in the background. The processes that are there when the agent first tells of a tool call count as its own, because a server may still be starting when the first turn begins.

A subagent can outlive its turn too, and it is no process of its own. The chat works until the agent says that it is done, or until a cancel.

## Starting and stopping

- A start is taken only while the chat is asleep. It raises the chat's process number. An event about an older process is dropped, and so is any event about a process while the chat is asleep.
- The agent is ready once its session is open and has the chat's mode, model and effort. Then the first waiting prompt goes out. An agent that refuses the mode has failed to start, so no prompt goes out in another one.
- A start that fails, or takes 60 seconds from the first tick after the process was started, leaves its reason on the chat. The next start clears it.
- Sleep is taken only while the chat is idle and not working.
- A chat that is archived or deleted goes to sleep first, and does nothing until that is done. One that works refuses both.

**A session that is gone.** An agent may no longer have the session of a chat that wakes. The chat then goes on in a new segment with a new session. The first prompt there goes out after a text with what was said last: the chat's newest note, and the user's and the agent's messages up to 32 KB in all and 8 KB each, with secrets hidden. A [handover](flows/handover.md) to another agent sends the same, once the user has seen it. The text has a message of its own in the thread, with the role `handover`. `segment.handover_pending` is true until it has gone out. An agent that crashes as it wakes keeps its session, because it has to answer once more after the error.

**Clean-up** follows every way to `Asleep`. Each row of the chat still marked as running is marked as cut short, and each open request as cancelled. The scope is ended, by the number of the process it belongs to. Waiting prompts are held.

When a write fails, the task ends the agent and gives the chat's place back all the same. The rows it could not write are put right when the helper next starts.

When the task itself panics, the supervisor does the clean-up. It ends the chat's scope, marks what ran as cut short, gives the place back and leaves the reason in `chat.last_error`. The next request gives the chat a new task.

## Prompts and turns

A turn is one of four kinds. A `prompt` turn starts when a prompt is sent. An `answer` turn starts when the answer to a [question that stands](#requests) is sent. A `late` turn starts when the agent works by itself, as when a background command it waited for has finished. A `note` turn starts when the user asks for a [note](#notes).

- A prompt goes to the end of the queue. The first one is sent when the chat is idle and the queue is not held. Its message is saved before it goes to the agent.
- A turn that does not end well holds the queue, and so does an agent that stops. The prompts then wait until the user releases them. Prompts left in the queue by an earlier run of the helper wait too.
- `chat.queue_held` says that the queue is held, and `chat.queue_held_reason` says why: `turn_failed`, `cancelled`, `start_failed`, `agent_stopped` or `no_place`. The last one is for a [subagent in another agent](flows/cross-agent-subagents.md#places) that waits for a place, and the helper releases that queue by itself. A prompt that comes while a cancel is under way waits too. The chat's `state` is then `stopping`, and the queue is held as `cancelled` once the turn has ended.
- A waiting prompt can be taken out of the queue. With none left, the queue is no longer held.
- The mode, the model and the effort on the chat's row follow what the agent says is chosen. What a session opens with does not count, because the chat's own choices are set after that.
- With no turn open, a message, a thought, a new tool call or a new subagent opens a late turn. Nothing else does. An update to a tool call belongs to a call from an earlier turn, and is written on that call's row.
- A tool call still running when its turn ends is remembered, because a background command may end long after. It is forgotten when the scope stops being busy. After a cancel nothing is remembered: such a call is marked as cancelled.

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

## Notes

A note is what the chat's agent answers to a fixed prompt, `NOTE_PROMPT` in `crates/jdesk-core/src/note.rs`. The prompt asks for the headings Done, Decided and Left.

- A chat that works or waits for an answer writes no note. One that sleeps is woken for it.
- The turn goes before the prompts that wait. They stay held when they were held.
- When the turn has `ended`, its last reply becomes the note. Any other end leaves none, and so does an agent that does not start.

A new chat can start with a note, from any chat of the project. It goes to the agent in front of the first prompt, and has a message with the role `handover`. `segment.handover_text` keeps it until then.

## Requests

A request is an approval or a question.

- A request while a turn runs waits for the user. With no turn open, it opens a late turn first.
- A request while the chat is starting or stopping is answered as cancelled at once. While starting there is no turn, so it gets no row.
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
