import type { FakeChat } from "./chats.ts";

// Made-up chats that were started outside jdesk, in each of the states one can be in.

const minute = 60_000;
const day = 24 * 60 * minute;

export const outsideChatIDs = { stormLog: "storm-log", mooringRope: "mooring-rope", lanternGlass: "lantern-glass", sailPattern: "sail-pattern", netRepairs: "net-repairs" };

/** Another program writes these into "Storm log" while it is open. */
export const stormLines = [
  { prompt: "Add the wind from the pier.", reply: "The pier had 41 knots at noon. I put it beside the harbour's figure." },
  { prompt: "And the wave height?", reply: "Three metres at the outer buoy, falling since two o'clock." },
  { prompt: "Close the log for today.", reply: "The log is closed. The last line says the wind turned west at four." },
];

const patternTurns = [
  { prompt: "Draw a sail pattern for a boat as long as a hand.", steps: [{ reply: "The pattern is one triangle, 12 cm by 9 cm, with a 1 cm hem on the long side." }] },
  { prompt: "Which paper holds best in the wet?", steps: [{ reply: "Baking paper. It keeps its shape for about an hour." }] },
];

/** "Sail pattern" as its agent has it now, with one more turn than jdesk loaded. */
export const newerPattern: FakeChat["segments"][number] = {
  agent: "antigravity",
  age: 26 * 60 * minute,
  source: "load",
  turns: [...patternTurns, { prompt: "Make a second sail for the bow.", steps: [{ reply: "The second sail is half as wide, so both fold from one sheet." }] }],
};

export const outsideChats: FakeChat[] = [
  {
    ...{ id: outsideChatIDs.stormLog, title: "Storm log", project: "lighthouse", age: 6 * minute, origin: "outside" },
    segments: [
      {
        ...{ agent: "claude", age: 50 * minute, source: "read" },
        turns: [
          {
            prompt: "Write up the storm from the harbour's readings.",
            steps: [
              { kind: "read", title: "Read readings.csv", file: "data/readings.csv", seconds: 1 },
              { reply: "The storm came in at six and was strongest at noon, with 38 knots at the harbour." },
            ],
          },
        ],
      },
    ],
  },
  {
    ...{ id: outsideChatIDs.mooringRope, title: "Mooring rope", project: "orchard", age: 3 * 60 * minute, origin: "outside" },
    segments: [
      {
        ...{ agent: "claude", age: 5 * 60 * minute, source: "read", isShort: true },
        turns: [{ prompt: "Then which knot should hold the ladder?", steps: [{ reply: "A round turn and two half hitches. It holds under load and comes loose when you want it to." }] }],
      },
    ],
  },
  {
    ...{ id: outsideChatIDs.lanternGlass, title: "Lantern glass", project: "lighthouse", age: 2 * day, origin: "outside", activity: "Four panes fit in the crate" },
    segments: [
      { agent: "codex", age: 2 * day + 60 * minute, source: "read", turns: [{ prompt: "How many panes does the lantern need?", steps: [{ reply: "Eight, each 60 cm wide." }] }] },
      { agent: "codex", age: 2 * day + 20 * minute, isCopy: true, turns: [{ prompt: "Can they come in one crate?", steps: [{ reply: "Four panes fit in the crate, so it takes two." }] }] },
    ],
  },
  {
    ...{ id: outsideChatIDs.sailPattern, title: "Sail pattern", project: "paper-boats", age: day, origin: "outside" },
    segments: [{ agent: "antigravity", age: 26 * 60 * minute, source: "load", turns: patternTurns }],
  },
];

/** HTML that would run a script, as the title of a session that another program named. */
export const hostileSessionTitle = `Kites <img src="x" onerror="document.title='run'">`;

/** Listed by its agent, and saved as a chat only when it is opened. */
export const unopenedChats: FakeChat[] = [
  {
    ...{ id: outsideChatIDs.netRepairs, title: "Net repairs", project: "lighthouse", age: 5 * 60 * minute, origin: "outside" },
    segments: [
      {
        agent: "antigravity",
        age: 6 * 60 * minute,
        source: "load",
        turns: [{ prompt: "How do I mend a hole as wide as my hand?", steps: [{ reply: "Cut the hole square, then tie new mesh from the top left knot." }] }],
      },
    ],
  },
  {
    ...{ id: "hostile-session", title: hostileSessionTitle, project: "paper-boats", age: 6 * 60 * minute, origin: "outside" },
    segments: [{ agent: "antigravity", age: 6 * 60 * minute, source: "load", turns: [{ prompt: "Read the page about kites.", steps: [{ reply: "The page is about kites." }] }] }],
  },
];

/** Found the first time the agents are asked again. */
export const laterChat: FakeChat = {
  ...{ id: "gull-counts", title: "Gull counts", project: null, age: 2 * minute, origin: "outside" },
  segments: [{ agent: "antigravity", age: 3 * minute, source: "load", turns: [{ prompt: "Count the gulls in the picture.", steps: [{ reply: "There are 23, and one may be a tern." }] }] }],
};
