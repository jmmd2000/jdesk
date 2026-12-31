import type { FakeChat, FakeSubagent, Step } from "./chats.ts";

// Made-up chats with subagents, in each of the shapes the agents report them, and with children in other agents.

const minute = 60_000;

export const subagentChatIDs = { compared: "fog-range", waitingSubagents: "bell-tower", idleSubagent: "oil-use", callsOnly: "crane-folds" };
/** The prompt that two children were given. */
export const sharedPrompt = "How far does the fog bell carry over still water? Give one distance, and how sure you are.";

const readStep = (file: string, seconds = 1): Step => ({ kind: "read", title: `Read ${file}`, file, seconds });

/** Claude Code reports a child session: the prompt, the child's own calls and its answer. A call in the parent starts it. */
export const explorer: FakeSubagent = {
  ...{ id: "explorer", title: "Find callers of sendAlert", kind: "Explore", seconds: 52, call: "Agent" },
  recent: ["Read src/alerts/schedule.ts", "Search sendAlert in src/", "Found 3 callers"],
  steps: [
    { prompt: "Find every caller of `sendAlert`. Read only, and change nothing." },
    readStep("src/alerts/schedule.ts"),
    { kind: "search", title: "Search sendAlert in src/", seconds: 3 },
    { reply: "Found 3 callers: `schedule.ts`, `queue.ts` and the test. Only `schedule.ts` passes a time." },
  ],
};

const strayTester: FakeSubagent = {
  ...{ id: "bell-tester", title: "Test the bell timer", kind: "general-purpose", call: "Agent" },
  recent: ["Read config/bell.toml", "npm test -- bell", "npm run ring -- --times 2"],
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
  ...{ id: "oil-counter", title: "Count the oil deliveries", kind: null, seconds: 20 },
  recent: ["Counted 14 deliveries"],
  steps: [{ prompt: "Count the oil deliveries in the log." }, { reply: "Counted 14 deliveries, the last one in November." }],
};

/** Antigravity shows a subagent's calls and nothing that it wrote. */
const foldReader: FakeSubagent = {
  ...{ id: "fold-reader", title: "Read the folding notes", kind: "research", seconds: 31, call: "invoke_subagent", stopReason: "cancelled" },
  recent: ["Read folds/crane.json", "Read folds/boat.json"],
  steps: [readStep("folds/crane.json"), readStep("folds/boat.json")],
};

export const subagentChats: FakeChat[] = [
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
                  recent: ["Read docs/keeper.md", "The bell weighs 300 kg"],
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
        turns: [{ prompt: "Compare the crane with the boat.", steps: [{ subagent: foldReader }, { reply: "The crane has 9 folds more. I stopped the reader when it had both files." }] }],
      },
    ],
  },
];
