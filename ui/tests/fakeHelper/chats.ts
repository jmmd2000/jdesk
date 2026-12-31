import type { Agent, ApprovalRow, ChatRow, QuestionRow, ToolCallRow, TurnRow } from "../../src/lib/messages/rows.ts";
import { approvalOptions, commands, firstChoices, homeFolder, sessionOptions } from "./agents.ts";
import { hostileFile } from "./files.ts";
import { diffs, fileDiff } from "./diffs.ts";
import type { FakeRecord } from "./record.ts";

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
  subagent?: string;
  diff?: string;
}

type Step =
  | { thought: string }
  | { reply: string }
  | CallStep
  /** The approval is for the call before it. */
  | { approval: Pick<ApprovalRow, "kind" | "title" | "command" | "locations"> }
  | { question: Pick<QuestionRow, "message" | "options"> };

interface FakeTurn {
  prompt: string;
  steps: Step[];
  status?: TurnRow["status"];
  stalled?: boolean;
  error?: string;
}

interface FakeChat {
  id: string;
  title: string;
  project: string | null;
  /** How long ago the chat was last active. */
  age: number;
  state?: ChatRow["state"];
  origin?: ChatRow["origin"];
  activity?: string;
  /** Messages that wait. They are held when no turn runs. */
  queue?: string[];
  segments: { agent: Agent; age: number; turns: FakeTurn[] }[];
}

/** Another window answers the approval of this chat first. */
export const baitChatID = "fog-bell";
export const chatIDs = {
  ...{ tideAlerts: "tide-alerts", liveTurn: "chart-export", long: "station-names", planLimit: "harvest-totals" },
  ...{ pruning: "pruning-dates", guide: "keeper-guide", hostile: "hostile", bait: baitChatID },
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
              { kind: "edit", title: "Write sender.test.ts", file: "src/alerts/sender.test.ts", seconds: 2, subagent: "tester", diff: diffs.senderTest },
              { kind: "execute", title: "npm test -- alerts --run", seconds: 16 },
              { kind: "search", title: "Find callers of sendAlert", seconds: 3, subagent: "explorer" },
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
      { agent: "claude", age: 4 * day, turns: [{ prompt: "Why does the folding test fail now and then?", steps: [{ reply: "Two boats share one sheet, so the order of the tests matters." }] }] },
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
    id: "no-spaces",
    title: "Averyveryverylongtitlewithnospacesinitatallsoitcannotwrap",
    project: null,
    age: 6 * day,
    segments: [{ agent: "codex", age: 6 * day, turns: [{ prompt: "a".repeat(300), steps: [{ reply: "b".repeat(300) }, { kind: "other", title: "c".repeat(200), seconds: 4 }] }] }],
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
}

function toolCallRow({ chatID, turnID, folder, startedAt }: TurnPlace, step: CallStep, position: number): Omit<ToolCallRow, "change"> {
  return {
    ...{ id: `${turnID}-${position}`, turn_id: turnID, chat_id: chatID, position, subagent_id: step.subagent ?? null, subagent_title: step.subagent ?? null },
    ...{ kind: step.kind, title: step.title, status: step.seconds === undefined ? "in_progress" : "completed" },
    ...{ locations: step.file ? [step.file] : [], diffs: step.file && step.diff ? [fileDiff(`${folder}/${step.file}`, step.diff)] : [] },
    ...{ long_running: step.isLong ?? false, started_at: startedAt, ended_at: step.seconds === undefined ? null : startedAt + step.seconds * 1000 },
  };
}

function saveTurn(record: FakeRecord, place: TurnPlace, turn: FakeTurn): number {
  const { chatID, agent, segmentID, turnID, startedAt } = place;
  let { position } = place;
  record.save({
    table: "turn",
    row: { id: turnID, segment_id: segmentID, status: turn.status ?? "ended", stalled: turn.stalled ?? false, error: turn.error ?? null, started_at: startedAt },
  });

  const saveMessage = (role: "user" | "agent" | "thought", text: string) =>
    record.save({
      table: "message",
      row: { id: `${turnID}-${position}`, turn_id: turnID, chat_id: chatID, position: position++, role, subagent_id: null, text, attachments: [], final: true },
    });

  saveMessage("user", turn.prompt);
  for (const step of turn.steps) {
    if ("thought" in step) saveMessage("thought", step.thought);
    else if ("reply" in step) saveMessage("agent", step.reply);
    else if ("approval" in step)
      record.save({
        table: "approval",
        row: {
          ...{ id: `${turnID}-${position}`, turn_id: turnID, chat_id: chatID, position: position++, tool_call_id: `${turnID}-${position - 2}`, subagent_title: null },
          ...{ ...step.approval, options: approvalOptions[agent], asked_at: startedAt, answered_at: null, answer: null },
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

function saveChat(record: FakeRecord, chat: FakeChat, now: number): void {
  const folder = `${homeFolder}/${chat.project ?? "notes"}`;
  let position = 1;
  const extraCommands = chat.id === chatIDs.hostile ? [{ name: "fold", description: hostileDescription }] : [];
  chat.segments.forEach((segment, segmentIndex) => {
    const segmentID = `${chat.id}-segment-${segmentIndex}`;
    record.save({
      table: "segment",
      row: {
        id: segmentID,
        chat_id: chat.id,
        position: segmentIndex,
        agent: segment.agent,
        hidden: false,
        options: sessionOptions(segment.agent),
        commands: [...commands[segment.agent], ...extraCommands],
        started_at: now - segment.age,
      },
    });
    segment.turns.forEach((turn, turnIndex) => {
      // A running turn started a moment ago, so its clock shows a short time.
      const startedAt = turn.status === "running" ? now - 42_000 : now - segment.age + turnIndex * minute;
      position = saveTurn(record, { chatID: chat.id, agent: segment.agent, segmentID, turnID: `${segmentID}-turn-${turnIndex}`, position, startedAt, folder }, turn);
    });
  });
  const agent = chat.segments.at(-1)?.agent ?? null;
  const isIdle = chat.state === undefined;
  const queue = (chat.queue ?? []).map((text, index) => ({ id: `${chat.id}-waiting-${index}`, text, attachments: [] }));
  record.save({
    table: "chat",
    row: {
      ...{ id: chat.id, project_id: chat.project, folder, title: chat.title, title_by_user: null },
      ...{ origin: chat.origin ?? "jdesk", archived_at: null, last_error: null, last_activity_at: now - chat.age, seen_change: 0 },
      ...{ state: chat.state ?? "idle", agent, ...firstChoices(agent ?? "claude") },
      ...{ queue, queue_held: isIdle && queue.length > 0, activity: chat.activity ?? null, turn_started_at: isIdle ? null : now - 42_000 },
    },
  });
}

export function fillRecord(record: FakeRecord, now: number): void {
  for (const project of projects) record.save({ table: "project", row: { id: project, name: project, path: `${homeFolder}/${project}` } });
  for (const chat of chats) saveChat(record, chat, now);
}
