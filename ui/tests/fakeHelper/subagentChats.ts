import type { FakeChat, FakeSubagent, Step } from "./chats.ts";
import { diffs } from "./diffs.ts";

// Made-up chats with subagents, in each of the shapes the agents report them, and with children in other agents.

const minute = 60_000;

export const subagentChatIDs = { compared: "fog-range", waitingSubagents: "bell-tower", idleSubagent: "oil-use", callsOnly: "crane-folds", manySubagents: "alert-tries" };
/** The prompt that two children were given. */
export const sharedPrompt = "How far does the fog bell carry over still water? Give one distance, and how sure you are.";

const readStep = (file: string, seconds = 1): Step => ({ kind: "read", title: `Read ${file}`, file, seconds });

/** Claude Code reports a child session: the prompt, the child's own calls and its answer. A call in the parent starts it. */
export const explorer: FakeSubagent = {
  ...{ id: "explorer", title: "Find callers of sendAlert", kind: "Explore", model: "haiku", seconds: 52, call: "Agent" },
  steps: [
    { prompt: "Find every caller of `sendAlert`. Read only, and change nothing." },
    readStep("src/alerts/schedule.ts"),
    { kind: "search", title: "Search sendAlert in src/", seconds: 3 },
    { reply: "Found 3 callers: `schedule.ts`, `queue.ts` and the test. Only `schedule.ts` passes a time." },
  ],
};

export const tester: FakeSubagent = {
  ...{ id: "tester", title: "tester", kind: "general-purpose", seconds: 65, call: "Agent", stopReason: "max_turn_requests" },
  steps: [
    { prompt: "Write tests for the sender." },
    { kind: "edit", title: "Write sender.test.ts", file: "src/alerts/sender.test.ts", seconds: 2, diff: diffs.senderTest },
    { kind: "execute", title: "npm test -- sender", seconds: 11 },
  ],
};

const strayTester: FakeSubagent = {
  ...{ id: "bell-tester", title: "Test the bell timer", kind: "general-purpose", model: "opus", call: "Agent" },
  steps: [
    { prompt: "Test the bell timer with two rings." },
    readStep("config/bell.toml"),
    { kind: "execute", title: "npm test -- bell", seconds: 9 },
    { kind: "execute", title: "npm run ring -- --times 2" },
    { approval: { kind: "execute", title: "npm run ring", command: "npm run ring -- --times 2", locations: [] } },
  ],
};

/** Codex names no call, and its subagent can be idle while the parent's turn goes on. */
const oilCounter: FakeSubagent = {
  ...{ id: "oil-counter", title: null, kind: null, model: "gpt-5-codex", seconds: 20 },
  steps: [{ prompt: "Count the oil deliveries in the log." }, { reply: "Counted 14 deliveries, the last one in November." }],
};

/** Antigravity shows what a subagent was asked and its calls, and nothing that it wrote. */
const foldReader: FakeSubagent = {
  ...{ id: "fold-reader", title: "Folding Notes Reader", kind: "research", model: "flash_lite", seconds: 31, call: "invoke_subagent", stopReason: "cancelled" },
  steps: [{ prompt: "Read the folding notes of the crane and the boat." }, readStep("folds/crane.json"), readStep("folds/boat.json")],
};

const foldCounter: FakeSubagent = {
  ...{ id: "fold-counter", title: "Fold Counter", kind: "self", model: "flash_lite", after: 12, seconds: 44, call: "invoke_subagent" },
  steps: [{ prompt: "Count the folds of the crane and the boat, and give both numbers." }],
};

/** A turn with subagents of its own, one of which started another, and with children in other agents. */
const tries: FakeSubagent[] = [
  {
    ...{ id: "tries-callers", title: "Read how alerts are sent", kind: "Explore", model: "haiku", after: 1, seconds: 12, call: "Agent" },
    steps: [{ prompt: "Read how an alert is sent. Change nothing." }, readStep("src/alerts/queue.ts", 2), { reply: "The queue sends each alert once, and drops it when it fails." }],
  },
  {
    ...{ id: "tries-tests", title: "Write the sender tests", kind: "general-purpose", model: "opus", effort: "medium", after: 3, seconds: 31, call: "Agent" },
    steps: [
      { prompt: "Write tests for the sender. Cover a send that fails three times." },
      readStep("src/alerts/sender.ts", 4),
      { kind: "execute", title: "npm test -- sender", seconds: 26 },
      { reply: "42 tests pass, and 6 of them are new." },
    ],
  },
  {
    ...{ id: "tries-cases", title: "List the edge cases", kind: "Explore", model: "haiku", parentID: "tries-tests", after: 7, seconds: 11 },
    steps: [{ prompt: "List the edge cases of a retry around midnight." }, readStep("docs/time.md", 6), { reply: "6 cases, the time zone change among them." }],
  },
  {
    ...{ id: "tries-format", title: "Look up the tide table format", kind: "Explore", model: "haiku", after: 19, call: "Agent" },
    steps: [{ prompt: "Find how the tide table marks a missing reading." }, readStep("docs/tides.md", 5), { kind: "fetch", title: "Fetch tides.example.org/format" }],
  },
];

export const subagentChats: FakeChat[] = [
  {
    ...{ id: subagentChatIDs.manySubagents, title: "Alert tries", project: "lighthouse", age: 3 * minute, state: "working" },
    segments: [
      {
        agent: "claude",
        age: 3 * minute,
        turns: [
          {
            prompt: "Send a failed tide alert again, three times at most. Check it before you finish.",
            status: "running",
            steps: [{ reply: "I'll split this up." }, ...tries.map(subagent => ({ subagent }))],
          },
        ],
      },
    ],
  },
  {
    ...{ id: "alert-tries-codex", title: "Lint the queue", project: "lighthouse", age: 2 * minute, activity: "eslint isn't installed in this folder", model: "gpt-5-codex", effort: "low" },
    child: { parentID: subagentChatIDs.manySubagents, status: "failed", seconds: 18 },
    segments: [{ agent: "codex", age: 2 * minute, turns: [{ prompt: "Run the linter on the alerts.", status: "failed", error: "eslint isn't installed in this folder", steps: [] }] }],
  },
  {
    ...{ id: subagentChatIDs.compared, title: "Fog bell range", project: "lighthouse", age: 34 * minute, activity: "Both say about two miles" },
    segments: [
      {
        agent: "claude",
        age: 40 * minute,
        turns: [
          {
            prompt: "Ask two other models how far the fog bell carries, and look the bell up yourself.",
            steps: [
              {
                subagent: {
                  ...explorer,
                  id: "bell-explorer",
                  title: "Look up the bell",
                  steps: [readStep("docs/keeper.md"), { reply: "The bell weighs 300 kg." }],
                },
              },
              { reply: "Both say about two miles over still water. They differ on how much the wind takes off, so I would plan for one." },
            ],
          },
        ],
      },
    ],
  },
  {
    ...{ id: "fog-range-codex", title: "Fog bell range, worked out", project: "lighthouse", age: 37 * minute, activity: "About 2.1 miles", model: "gpt-5-codex" },
    child: { parentID: subagentChatIDs.compared, status: "ended", seconds: 74 },
    segments: [
      {
        agent: "codex",
        age: 39 * minute,
        turns: [
          {
            prompt: sharedPrompt,
            steps: [
              readStep("docs/keeper.md"),
              { kind: "execute", title: "node scripts/bell-range.js --mass 300", seconds: 2 },
              {
                reply: `**About 2.1 miles.** I am fairly sure, within half a mile.

1. A 300 kg bell gives about 115 dB at one metre.
2. Sound falls by 6 dB each time the distance doubles.
3. Still water adds back about 3 dB, because it reflects.

| Wind | Range |
| --- | --- |
| None | 2.1 miles |
| Light, against | 1.2 miles |
| Strong, against | 0.5 miles |`,
              },
            ],
          },
        ],
      },
    ],
  },
  {
    ...{ id: "fog-range-antigravity", title: "Fog bell range, looked up", project: "lighthouse", age: 38 * minute, activity: "Two miles, from three sources", model: "gemini-3-pro" },
    child: { parentID: subagentChatIDs.compared, status: "ended", seconds: 41 },
    segments: [
      {
        agent: "antigravity",
        age: 39 * minute,
        turns: [
          {
            prompt: sharedPrompt,
            steps: [
              { kind: "fetch", title: "Search fog bell range", seconds: 4 },
              {
                reply:
                  "**Two miles**, in still air.\n\nThree keepers' handbooks give between one and a half and three miles for a bell of this size. I am not very sure, because none of them says how it was measured.\n\nWind matters more than the bell does. Against the wind, count on half.",
              },
            ],
          },
        ],
      },
    ],
  },
  {
    ...{ id: subagentChatIDs.waitingSubagents, title: "Bell tower", project: "lighthouse", age: 9 * minute, state: "approval" },
    segments: [
      {
        agent: "claude",
        age: 10 * minute,
        turns: [{ prompt: "Test the new bell timer, and have Codex check the rope.", status: "running", steps: [{ reply: "Both have started." }, { subagent: strayTester }] }],
      },
    ],
  },
  {
    ...{ id: "bell-tower-codex", title: "Check the rope", project: "lighthouse", age: 9 * minute, state: "approval", activity: "node scripts/rope-load.js", model: "gpt-5-codex" },
    child: { parentID: subagentChatIDs.waitingSubagents, status: "running", seconds: null },
    segments: [
      {
        agent: "codex",
        age: 9 * minute,
        turns: [
          {
            prompt: "Check that the rope holds the bell.",
            status: "running",
            steps: [
              { kind: "execute", title: "node scripts/rope-load.js" },
              { approval: { kind: "execute", title: "node scripts/rope-load.js", command: "node scripts/rope-load.js", locations: [] } },
            ],
          },
        ],
      },
    ],
  },
  {
    ...{ id: subagentChatIDs.idleSubagent, title: "Oil use", project: "lighthouse", age: 11 * minute, state: "working", activity: "Adding up the winter" },
    segments: [
      {
        agent: "codex",
        age: 12 * minute,
        turns: [{ prompt: "Work out how much oil the lamp used.", status: "running", steps: [{ subagent: oilCounter }, { reply: "The deliveries are counted. I'm adding up the winter now." }] }],
      },
    ],
  },
  {
    ...{ id: subagentChatIDs.callsOnly, title: "Crane folds", project: "paper-boats", age: 50 * minute },
    segments: [
      {
        agent: "antigravity",
        age: 55 * minute,
        turns: [
          {
            prompt: "Compare the crane with the boat.",
            steps: [{ subagent: foldReader }, { subagent: foldCounter }, { reply: "The crane has 9 folds more. I stopped the reader when it had both files." }],
          },
        ],
      },
    ],
  },
];
