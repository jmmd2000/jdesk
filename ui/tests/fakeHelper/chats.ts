import type { Agent, ApprovalRow, Attachment, ChatRow, QuestionRow, SegmentRow, ToolCallRow, TurnRow } from "../../src/lib/messages/rows.ts";
import { approvalOptions, commands, firstChoices, homeFolder, sessionOptions } from "./agents.ts";
import { hostileFile } from "./files.ts";
import { diffs, fileDiff } from "./diffs.ts";
import { drawnChatIDs, drawnChats } from "./drawnChats.ts";
import { messageChatIDs, messageChats } from "./messageChats.ts";
import { outsideChatIDs, outsideChats } from "./outsideChats.ts";
import type { FakeRecord } from "./record.ts";
import { explorer, subagentChatIDs, subagentChats, tester } from "./subagentChats.ts";

// Made-up projects and chats. None of them is real.

const minute = 60_000;
const day = 24 * 60 * minute;

/** `seconds` is how long the call took. With none, it is still running. */
interface CallStep {
  kind: string;
  title: string;
  file?: string;
  seconds?: number;
  isLong?: boolean;
  diff?: string;
}

export interface FakeSubagent {
  id: string;
  /** Codex gives none. */
  title: string | null;
  kind: string | null;
  model?: string;
  /** Seconds after its turn started. */
  after?: number;
  /** How long it worked. With none, it is still running. */
  seconds?: number;
  /** The ID of the subagent that started it. The main agent did when there is none. */
  parentID?: string;
  /** The title of the call that started it, when the agent has one. */
  call?: string;
  stopReason?: string;
  steps: Step[];
}

export type Step =
  | { prompt: string; images?: Attachment[] }
  | { subagent: FakeSubagent }
  | { thought: string }
  | { reply: string }
  | CallStep
  /** The approval is for the call before it. */
  | { approval: Pick<ApprovalRow, "kind" | "title" | "command" | "locations"> }
  | { question: Pick<QuestionRow, "message" | "options"> };

interface FakeTurn {
  prompt: string;
  images?: Attachment[];
  steps: Step[];
  status?: TurnRow["status"];
  stalled?: boolean;
  error?: string;
}

export interface FakeSegment {
  agent: Agent;
  age: number;
  /** `live` when it is left out. */
  source?: SegmentRow["source"];
  /** The segment is a copy of the session before it. */
  isCopy?: boolean;
  /** The history starts after the first message. */
  isShort?: boolean;
  turns: FakeTurn[];
}

export interface FakeChat {
  id: string;
  title: string;
  project: string | null;
  /** How long ago the chat was last active. */
  age: number;
  state?: ChatRow["state"];
  origin?: ChatRow["origin"];
  /** How long ago the chat was archived. */
  archivedAge?: number;
  activity?: string;
  /** Its last turn ended while nobody looked. */
  isUnread?: boolean;
  /** Messages that wait. They are held when no turn runs. */
  queue?: string[];
  model?: string;
  /** The first turn of another chat started this one. */
  child?: { parentID: string; status: TurnRow["status"]; seconds: number | null };
  segments: FakeSegment[];
}

/** Another window answers the approval of this chat first. */
export const baitChatID = "fog-bell";
export const chatIDs = {
  ...{ tideAlerts: "tide-alerts", liveTurn: "chart-export", long: "station-names", planLimit: "harvest-totals" },
  ...{ pruning: "pruning-dates", guide: "keeper-guide", hostile: "hostile", handedOver: "log-service", bait: baitChatID, archived: "door-paint" },
  ...subagentChatIDs,
  ...drawnChatIDs,
  ...messageChatIDs,
  ...outsideChatIDs,
};
/** HTML that would run a script, as a title from an agent. */
export const hostileTitle = `<img src="x" onerror="document.title='run'"><script>document.title='run'</script>`;
/** The same, as the description of a slash command. */
export const hostileDescription = `Fold a boat <img src="x" onerror="document.title='run'">`;
export const liveReply = `The export now writes one file per station. I'm checking three things before I call it done:

- **Column order** matches the old export, so saved spreadsheets still open.
- Empty readings are written as \`null\`, not as \`0\`.
- A station with no readings gets a file with a header and nothing else.

The first two pass. The third needs a station that has never reported, so I'm adding one to the test data and running the export again.`;

const projects = ["lighthouse", "orchard", "paper-boats"];
const readFiles = (folder: string, names: string[]): Step[] => names.map(name => ({ kind: "read", title: `Read ${name}`, file: `${folder}/${name}`, seconds: 1 }));

const chats: FakeChat[] = [
  ...subagentChats,
  ...drawnChats,
  ...messageChats,
  ...outsideChats,
  {
    id: chatIDs.tideAlerts,
    title: "Tide alerts",
    project: "lighthouse",
    age: 4 * minute,
    state: "approval",
    segments: [
      {
        agent: "claude",
        age: 100 * minute,
        turns: [
          {
            prompt: "Send an alert before a high tide. Three tries, then stop.",
            steps: [
              { thought: "The sender already has a queue. Retries fit there, and the tide table only has to say when." },
              ...readFiles("src/alerts", ["sender.ts", "queue.ts", "tideTable.ts", "schedule.ts", "sender.test.ts"]),
              { kind: "execute", title: "npm test -- alerts", seconds: 14 },
              { kind: "edit", title: "Edit queue.ts", file: "src/alerts/queue.ts", seconds: 1, diff: diffs.queueColumns },
              { kind: "edit", title: "Edit sender.ts", file: "src/alerts/sender.ts", seconds: 1, diff: diffs.sender },
              { kind: "edit", title: "Edit queue.ts", file: "src/alerts/queue.ts", seconds: 1, diff: diffs.queueRetry },
              { subagent: tester },
              { kind: "execute", title: "npm test -- alerts --run", seconds: 16 },
              { kind: "edit", title: "Write alert-flow.html", file: "/home/keeper/jdesk/artefacts/tide-alerts/alert-flow.html", seconds: 6 },
              { subagent: explorer },
              { reply: "Alerts are in and their 42 tests pass. An alert that fails is sent again three times, 2, 8 and 30 seconds apart, then marked `failed` with the last error kept." },
            ],
          },
        ],
      },
      {
        agent: "codex",
        age: 6 * minute,
        turns: [
          {
            prompt: "Add a test for an alert after a lost connection.",
            status: "running",
            steps: [
              { reply: "I'll add it beside the existing queue tests. It needs the new `attempts` column, so the test database has to be migrated first." },
              { kind: "execute", title: "npm run migrate -- --database lighthouse_test" },
              { approval: { kind: "execute", title: "npm run migrate", command: "npm run migrate -- --database lighthouse_test", locations: [] } },
            ],
          },
        ],
      },
    ],
  },
  {
    id: chatIDs.liveTurn,
    title: "Chart export",
    project: "lighthouse",
    age: 1 * minute,
    state: "working",
    activity: "Edit writer.ts",
    queue: ["Then run the whole suite once more."],
    segments: [
      {
        agent: "claude",
        age: 40 * minute,
        turns: [
          {
            prompt: "Export each station's readings to its own file.",
            status: "running",
            steps: [
              { thought: "One file per station means the writer has to be split from the query. The old column order has to stay." },
              ...readFiles("src/export", ["writer.ts", "columns.ts", "stations.ts"]),
              { kind: "edit", title: "Edit writer.ts", file: "src/export/writer.ts", seconds: 2, diff: diffs.writer },
              { kind: "execute", title: "npm test -- export", seconds: 21 },
            ],
          },
        ],
      },
    ],
  },
  {
    id: "keeper-guide",
    title: "Keeper's guide",
    project: "lighthouse",
    age: 90 * minute,
    activity: "The guide is in docs/keeper.md",
    segments: [
      {
        agent: "claude",
        age: 120 * minute,
        turns: [{ prompt: "Write a short guide for a new keeper.", steps: [{ reply: "The guide is in `docs/keeper.md`. It covers the lamp, the log and the fog bell." }] }],
      },
    ],
  },
  {
    id: chatIDs.handedOver,
    title: "Log service",
    project: "lighthouse",
    age: 95 * minute,
    activity: "The log is written every hour",
    segments: [
      {
        agent: "claude",
        age: 125 * minute,
        turns: [
          { prompt: "The log service needs a key. Use sk-example-0000 while you test.", steps: [{ reply: "The key works. I keep it out of the repo." }] },
          { prompt: "Write the log every hour.", steps: [{ reply: "The log is written every hour, and once more when the lamp goes out." }] },
        ],
      },
    ],
  },
  {
    id: "pruning-dates",
    title: "Pruning dates",
    project: "orchard",
    age: 20 * minute,
    state: "question",
    segments: [
      {
        agent: "claude",
        age: 30 * minute,
        turns: [
          {
            prompt: "Work out pruning dates for the pear trees.",
            status: "running",
            steps: [
              { reply: "Two calendars in the repo disagree, so I need to know which one to follow." },
              {
                question: {
                  message: "Which calendar is right for the pear trees?",
                  options: {
                    type: "object",
                    properties: {
                      question_0: {
                        type: "string",
                        title: "Calendar",
                        oneOf: [
                          { const: "North wall", title: "North wall", description: "Prunes a week later." },
                          { const: "South wall", title: "South wall", description: "Prunes at the first thaw." },
                        ],
                      },
                      question_0_custom: { type: "string", title: "Other", description: "Type your own answer, or add a note to the option you chose above (optional)." },
                    },
                  },
                },
              },
            ],
          },
        ],
      },
    ],
  },
  {
    id: chatIDs.planLimit,
    title: "Harvest totals with a name that is far too long to fit",
    project: "orchard",
    age: 2 * day,
    activity: "Row 4 has two baskets with one number",
    queue: ["Leave row 4 out, and carry on.", "Then write the totals to totals.csv."],
    segments: [
      {
        agent: "claude",
        age: 2 * day + 30 * minute,
        turns: [
          { prompt: "Add up the harvest by row.", status: "cancelled", steps: [{ reply: "I'll start with the scales' log." }] },
          {
            prompt: "Carry on, but use the baskets.",
            status: "failed",
            error: "Claude's plan limit was reached. It resets at 19:00.",
            steps: [{ kind: "read", title: "Read baskets.csv", file: "data/baskets.csv", seconds: 1 }, { reply: "Row 4 has two baskets with one number." }],
          },
        ],
      },
    ],
  },
  {
    id: chatIDs.long,
    title: "Station names",
    project: "paper-boats",
    age: 3 * day,
    activity: "Station 60 is spelled the same in both lists",
    segments: [
      {
        agent: "codex",
        age: 3 * day + 300 * minute,
        turns: Array.from({ length: 60 }, (_, index) => ({
          prompt: `Check the name of station ${index + 1}.`,
          steps: [
            ...(index === 0 ? [{ kind: "edit", title: "Write stations.json", file: "stations/stations.json", seconds: 3, diff: diffs.stations }] : []),
            { kind: "read", title: `Read station${index + 1}.json`, file: `stations/station${index + 1}.json`, seconds: 1 },
            { reply: `Station ${index + 1} is spelled the same in both lists.` },
          ],
        })),
      },
    ],
  },
  {
    id: "folding-test",
    title: "Folding test that fails now and then",
    project: "paper-boats",
    age: 4 * day,
    origin: "outside",
    segments: [
      {
        agent: "claude",
        age: 4 * day,
        source: "read",
        turns: [{ prompt: "Why does the folding test fail now and then?", steps: [{ reply: "Two boats share one sheet, so the order of the tests matters." }] }],
      },
    ],
  },
  {
    id: chatIDs.bait,
    title: "Fog bell",
    project: "lighthouse",
    age: 12 * minute,
    state: "approval",
    segments: [
      {
        agent: "claude",
        age: 15 * minute,
        turns: [
          {
            prompt: "Ring the bell every two minutes in fog.",
            status: "running",
            steps: [
              { reply: "The timer needs a new setting." },
              { kind: "edit", title: "Edit bell.toml", file: "config/bell.toml" },
              { approval: { kind: "edit", title: "Edit bell.toml", command: null, locations: ["config/bell.toml"] } },
            ],
          },
        ],
      },
    ],
  },
  {
    id: chatIDs.hostile,
    title: hostileTitle,
    project: "paper-boats",
    age: 13 * minute,
    state: "approval",
    segments: [
      {
        agent: "codex",
        age: 14 * minute,
        turns: [
          {
            prompt: "Read the page about paper boats.",
            status: "running",
            steps: [
              { reply: `Kites fold from one sheet too. ${hostileTitle}` },
              { kind: "edit", title: hostileTitle, file: hostileFile, seconds: 1, diff: diffs.hostile },
              { kind: "fetch", title: hostileTitle },
              { approval: { kind: "fetch", title: hostileTitle, command: null, locations: [] } },
            ],
          },
        ],
      },
    ],
  },
  {
    id: "markdown",
    title: "Everything a reply can hold",
    project: null,
    age: 5 * day,
    segments: [
      {
        agent: "antigravity",
        age: 5 * day,
        turns: [
          {
            prompt: "Compare the two lamps.\nKeep it short, and see https://example.com/a-very-long-address-with-no-place-to-break/lamps/first-order/second-order/third-order",
            steps: [
              {
                reply: `## Lamps

The *first* lamp is brighter, and the **second** one lasts. See [the notes](https://example.com/lamps) or [this file](file:///srv/lamps.txt).

1. Trim the wick
2. Fill the tank
   - Half full in summer
   - Full in winter

> A lamp left alone goes out.

| Lamp | Range | Hours | Oil used in one night | Keeper who looked after it |
| --- | --- | --- | --- | --- |
| First order | 20 miles | 9 | 4 litres | The one with the red hat |
| Third order | 12 miles | 14 | 2 litres | Nobody |

\`\`\`ts
export function lampRange(order: number, height: number): number { return Math.round(20 / order + Math.sqrt(height) * 2.08); }
\`\`\`

---

- [x] First lamp
- [ ] Second lamp

<b>Raw HTML</b> stays as text, and ![so does a picture](https://example.com/lamp.png).`,
              },
            ],
          },
        ],
      },
    ],
  },
  {
    ...{ id: chatIDs.archived, title: "Paint for the door", project: "lighthouse", age: 20 * day, archivedAge: 6 * day },
    segments: [
      { agent: "claude", age: 20 * day, turns: [{ prompt: "Which paint lasts in salt air?", steps: [{ reply: "Two coats of alkyd over a zinc primer. Plan for new paint every five years." }] }] },
    ],
  },
  {
    ...{ id: "ladder-rungs", title: "Ladder rungs", project: null, age: 40 * day, archivedAge: 3 * day, origin: "outside" },
    segments: [
      { agent: "codex", age: 40 * day, source: "read", turns: [{ prompt: "How far apart are the rungs?", steps: [{ reply: "28 cm, measured from the top of one to the top of the next." }] }] },
    ],
  },
];

interface TurnPlace {
  chatID: string;
  agent: Agent;
  segmentID: string;
  turnID: string;
  position: number;
  startedAt: number;
  folder: string;
  /** Set inside a subagent. */
  subagent?: FakeSubagent;
}

function toolCallRow({ chatID, turnID, folder, startedAt, subagent }: TurnPlace, step: CallStep, position: number): Omit<ToolCallRow, "change"> {
  return {
    ...{ id: `${turnID}-${position}`, turn_id: turnID, chat_id: chatID, position, agent_tool_id: `agent-${turnID}-${position}` },
    ...{ subagent_id: subagent?.id ?? null, subagent_title: subagent?.title ?? null },
    ...{ kind: step.kind, title: step.title, status: step.seconds === undefined ? "in_progress" : "completed", has_text: step.title === "npm test -- alerts" },
    ...{ locations: step.file ? [step.file] : [], diffs: step.file && step.diff ? [fileDiff(`${folder}/${step.file}`, step.diff)] : [] },
    ...{ long_running: step.isLong ?? false, started_at: startedAt, ended_at: step.seconds === undefined ? null : startedAt + step.seconds * 1000 },
  };
}

function saveTurn(record: FakeRecord, place: TurnPlace, turn: FakeTurn): number {
  const { segmentID, turnID, startedAt, position } = place;
  record.save({
    table: "turn",
    row: { id: turnID, segment_id: segmentID, position, kind: "prompt", status: turn.status ?? "ended", stalled: turn.stalled ?? false, error: turn.error ?? null, started_at: startedAt },
  });
  return saveSteps(record, place, [{ prompt: turn.prompt, images: turn.images }, ...turn.steps]);
}

/** Saves a subagent after the call that starts it, then what it did. */
function saveSubagent(record: FakeRecord, place: TurnPlace, subagent: FakeSubagent): number {
  const { chatID, turnID, startedAt } = place;
  const { id, title, kind, seconds, call, stopReason = "end_turn", model = null, after = 0, parentID = null } = subagent;
  let { position } = place;
  let agentToolID: string | null = null;
  if (call !== undefined) {
    const row = toolCallRow(place, { kind: "think", title: call, seconds }, position);
    record.save({ table: "tool_call", row });
    agentToolID = row.agent_tool_id;
    position += 1;
  }
  const isRunning = seconds === undefined;
  const start = startedAt + after * 1000;
  const prompt = subagent.steps.flatMap(step => ("prompt" in step ? step.prompt : []))[0];
  const answer = subagent.steps.flatMap(step => ("reply" in step ? step.reply : [])).at(-1);
  record.save({
    table: "subagent",
    row: {
      ...{ id, chat_id: chatID, turn_id: turnID, position, agent_tool_id: agentToolID, parent_subagent_id: parentID, title, kind, model, effort: null },
      ...{ prompt_start: prompt ?? null, answer_start: isRunning ? null : (answer ?? null) },
      ...{ state: isRunning ? "running" : "idle", stop_reason: isRunning ? null : stopReason, started_at: start, ended_at: isRunning ? null : start + seconds * 1000 },
    },
  });
  return saveSteps(record, { ...place, position, subagent }, subagent.steps);
}

/** Returns the position after the last step. */
function saveSteps(record: FakeRecord, place: TurnPlace, steps: Step[]): number {
  const { chatID, agent, turnID, startedAt, subagent } = place;
  let { position } = place;
  const saveMessage = (role: "user" | "agent" | "thought", text: string, attachments: Attachment[] = []) =>
    record.save({
      table: "message",
      row: { id: `${turnID}-${position}`, turn_id: turnID, chat_id: chatID, position: position++, role, subagent_id: subagent?.id ?? null, text, attachments, final: true },
    });

  for (const step of steps) {
    if ("prompt" in step) saveMessage("user", step.prompt, step.images);
    else if ("subagent" in step) position = saveSubagent(record, { ...place, position }, step.subagent);
    else if ("thought" in step) saveMessage("thought", step.thought);
    else if ("reply" in step) saveMessage("agent", step.reply);
    else if ("approval" in step)
      record.save({
        table: "approval",
        row: {
          ...{ id: `${turnID}-${position}`, turn_id: turnID, chat_id: chatID, position: position++, tool_call_id: `${turnID}-${position - 2}`, subagent_title: subagent?.title ?? null },
          ...{ ...step.approval, options: approvalOptions[agent], asked_at: startedAt, answered_at: null, answer: null, extra: {} },
        },
      });
    else if ("question" in step)
      record.save({
        table: "question",
        row: {
          ...{ id: `${turnID}-${position}`, turn_id: turnID, chat_id: chatID, position: position++, tool_call_id: null, subagent_title: null },
          ...{ ...step.question, asked_at: startedAt, answered_at: null, answer: null },
        },
      });
    else {
      record.save({ table: "tool_call", row: toolCallRow(place, step, position) });
      position += 1;
    }
  }
  return position;
}

function childOrigin({ child, segments }: FakeChat, now: number): ChatRow["child"] {
  if (!child) return null;
  const { parentID, status, seconds } = child;
  const startedAt = seconds === null ? now - 42_000 : now - segments[0].age;
  return {
    ...{ parent_chat_id: parentID, parent_turn_id: `${parentID}-segment-0-turn-0`, prompt: segments[0].turns[0].prompt, status },
    ...{ started_at: startedAt, ended_at: seconds === null ? null : startedAt + seconds * 1000 },
  };
}

/** Saves a segment with its turns, from a position in the chat. Returns the position after them. */
export function saveSegment(record: FakeRecord, chat: Pick<FakeChat, "id" | "project">, segment: FakeSegment, place: { index: number; position: number; now: number }): number {
  const segmentID = `${chat.id}-segment-${place.index}`;
  const extraCommands = chat.id === chatIDs.hostile ? [{ name: "fold", description: hostileDescription, source: "agent" as const, input: null }] : [];
  record.save({
    table: "segment",
    row: {
      ...{ id: segmentID, chat_id: chat.id, position: place.index, agent: segment.agent, source: segment.source ?? "live", read_short: segment.isShort ?? false, messages_only: false, hidden: false },
      fork_of: segment.isCopy ? "session" : null,
      ...{ options: sessionOptions(segment.agent), commands: [...commands[segment.agent], ...extraCommands], started_at: place.now - segment.age },
    },
  });
  let { position } = place;
  segment.turns.forEach((turn, turnIndex) => {
    // A running turn started a moment ago, so its clock shows a short time.
    const startedAt = turn.status === "running" ? place.now - 42_000 : place.now - segment.age + turnIndex * minute;
    const turnPlace = { chatID: chat.id, agent: segment.agent, segmentID, turnID: `${segmentID}-turn-${turnIndex}`, position, startedAt, folder: chatFolder(chat) };
    position = saveTurn(record, turnPlace, turn);
  });
  return position;
}

export function chatFolder({ project }: Pick<FakeChat, "project">): string {
  return `${homeFolder}/${project ?? "notes"}`;
}

export function saveChat(record: FakeRecord, chat: FakeChat, now: number): void {
  let position = 1;
  chat.segments.forEach((segment, index) => {
    position = saveSegment(record, chat, segment, { index, position, now });
  });
  const { agent, source = "live" } = chat.segments.at(-1) ?? { agent: null };
  const isIdle = chat.state === undefined;
  const queue = (chat.queue ?? []).map((text, index) => ({ id: `${chat.id}-waiting-${index}`, text, attachments: [], goes_in: false }));
  record.save({
    table: "chat",
    row: {
      ...{ id: chat.id, project_id: chat.project, folder: chatFolder(chat), title: chat.title, title_by_user: null },
      ...{ origin: chat.origin ?? "jdesk", archived_at: chat.archivedAge === undefined ? null : now - chat.archivedAge, last_error: null, last_activity_at: now - chat.age },
      ...{ state: chat.state ?? "idle", agent, ...firstChoices(agent ?? "claude"), ...(chat.model && { model: chat.model }) },
      ...{ queue, queue_held: isIdle && queue.length > 0, activity: chat.activity ?? null, turn_started_at: isIdle ? null : now - 42_000 },
      agents: [...new Set(chat.segments.map(segment => segment.agent).reverse())],
      ...{ source, is_shared: source !== "live", queue_held_reason: null },
      child: childOrigin(chat, now),
      ...{ generation: 0, seen_change: chat.isUnread ? 0 : record.change + 1 },
    },
  });
}

export function fillRecord(record: FakeRecord, now: number): void {
  for (const project of projects) record.save({ table: "project", row: { id: project, name: project, path: `${homeFolder}/${project}` } });
  // The chats are listed in the order in which something last happened in them.
  for (const chat of chats.toSorted((first, second) => second.age - first.age)) saveChat(record, chat, now);
}
