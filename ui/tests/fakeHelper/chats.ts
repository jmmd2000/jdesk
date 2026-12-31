import type { Agent, ChatRow, TurnRow } from "../../src/lib/messages/rows.ts";
import type { FakeRecord } from "./record.ts";

// Made-up projects and chats. None of them is real.

const minute = 60_000;
const day = 24 * 60 * minute;

type Step =
  | { thought: string }
  | { reply: string }
  /** `seconds` is how long the call took. With none, it is still running. */
  | { kind: string; title: string; file?: string; seconds?: number; isLong?: boolean; subagent?: string };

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
  segments: { agent: Agent; age: number; turns: FakeTurn[] }[];
}

export const chatIDs = { tideAlerts: "tide-alerts", liveTurn: "chart-export", long: "station-names", planLimit: "harvest-totals" };
export const liveReplyID = "chart-export-live-reply";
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
              { kind: "edit", title: "Edit queue.ts", file: "src/alerts/queue.ts", seconds: 1 },
              { kind: "edit", title: "Edit sender.ts", file: "src/alerts/sender.ts", seconds: 1 },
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
              { kind: "edit", title: "Edit writer.ts", file: "src/export/writer.ts", seconds: 2 },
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
        agent: "antigravity",
        age: 30 * minute,
        turns: [{ prompt: "Work out pruning dates for the pear trees.", status: "running", steps: [{ reply: "Two calendars in the repo disagree. Which one is right?" }] }],
      },
    ],
  },
  {
    id: chatIDs.planLimit,
    title: "Harvest totals with a name that is far too long to fit",
    project: "orchard",
    age: 2 * day,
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
    segments: [
      {
        agent: "codex",
        age: 3 * day + 300 * minute,
        turns: Array.from({ length: 60 }, (_, index) => ({
          prompt: `Check the name of station ${index + 1}.`,
          steps: [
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

function saveTurn(record: FakeRecord, place: { chatID: string; segmentID: string; turnID: string; position: number; startedAt: number }, turn: FakeTurn): number {
  const { chatID, segmentID, turnID, startedAt } = place;
  let { position } = place;
  record.save({
    table: "turn",
    row: { id: turnID, segment_id: segmentID, status: turn.status ?? "ended", stalled: turn.stalled ?? false, error: turn.error ?? null, started_at: startedAt },
  });

  const saveMessage = (role: "user" | "agent" | "thought", text: string) =>
    record.save({
      table: "message",
      row: { id: `${turnID}-${position}`, turn_id: turnID, chat_id: chatID, position: position++, role, subagent_id: null, text, final: true },
    });

  saveMessage("user", turn.prompt);
  for (const step of turn.steps) {
    if ("thought" in step) saveMessage("thought", step.thought);
    else if ("reply" in step) saveMessage("agent", step.reply);
    else
      record.save({
        table: "tool_call",
        row: {
          ...{ id: `${turnID}-${position}`, turn_id: turnID, chat_id: chatID, position: position++, subagent_id: step.subagent ?? null },
          ...{ kind: step.kind, title: step.title, status: step.seconds === undefined ? "in_progress" : "completed" },
          ...{ locations: step.file ? [step.file] : [], long_running: step.isLong ?? false },
          ...{ started_at: startedAt, ended_at: step.seconds === undefined ? null : startedAt + step.seconds * 1000 },
        },
      });
  }
  return position;
}

function saveChat(record: FakeRecord, chat: FakeChat, now: number): void {
  let position = 1;
  chat.segments.forEach((segment, segmentIndex) => {
    const segmentID = `${chat.id}-segment-${segmentIndex}`;
    record.save({
      table: "segment",
      row: { id: segmentID, chat_id: chat.id, position: segmentIndex, agent: segment.agent, hidden: false, started_at: now - segment.age },
    });
    segment.turns.forEach((turn, turnIndex) => {
      // A running turn started a moment ago, so its clock shows a short time.
      const startedAt = turn.status === "running" ? now - 42_000 : now - segment.age;
      position = saveTurn(record, { chatID: chat.id, segmentID, turnID: `${segmentID}-turn-${turnIndex}`, position, startedAt }, turn);
    });
  });
  record.save({
    table: "chat",
    row: {
      ...{ id: chat.id, project_id: chat.project, folder: `/home/keeper/${chat.project ?? "notes"}`, title: chat.title, title_by_user: null },
      ...{ origin: chat.origin ?? "jdesk", archived_at: null, last_error: null, last_activity_at: now - chat.age },
      ...{ state: chat.state ?? "idle", agent: chat.segments.at(-1)?.agent ?? null },
    },
  });
}

export function fillRecord(record: FakeRecord, now: number): void {
  for (const project of projects) record.save({ table: "project", row: { id: project, name: project } });
  for (const chat of chats) saveChat(record, chat, now);
}

/** The reply that grows while someone watches. */
export function saveLiveReply(record: FakeRecord, text: string, isFinal: boolean) {
  return record.save({
    table: "message",
    row: {
      ...{ id: liveReplyID, turn_id: `${chatIDs.liveTurn}-segment-0-turn-0`, chat_id: chatIDs.liveTurn, position: 100 },
      ...{ role: "agent", subagent_id: null, text, final: isFinal },
    },
  });
}
