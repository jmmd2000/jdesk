import type { Attachment } from "../../src/lib/messages/rows.ts";
import type { FakeChat } from "./chats.ts";
import { storeBytes } from "./content.ts";
import { drawTideChart } from "./pictures.ts";

// Chats with messages that need more room than a line of text.

const day = 24 * 60 * 60_000;

export const messageChatIDs = { longMessage: "winter-checks", images: "tide-photos", replyPosition: "beacon-checks" };

const checks = [
  ...["Fill the oil tank", "Trim the wicks", "Grease the turning gear", "Clean the lens", "Paint the rail", "Test the bell", "Dry the rope", "Seal the lower door"],
  ...["Count the spare glass", "Mend the stair light", "Oil the hinges", "Clear the gutters", "Check the chimney", "Label the shelves", "Write the log for the year"],
];

/** A message of more lines than are shown at first. */
const winterChecks = `Put these checks in the order in which they have to happen before winter:

${checks.map((check, index) => `${index + 1}. ${check}`).join("\n")}

Say which of them need two people.`;

function chartImage(name: string, water: [red: number, green: number, blue: number]): Attachment {
  const bytes = drawTideChart(water);
  return { hash: storeBytes(bytes), name, mime_type: "image/png", size: bytes.length };
}

const charts = [chartImage("spring.png", [88, 128, 196]), chartImage("summer.png", [96, 160, 132]), chartImage("autumn.png", [196, 132, 84])];

export const messageChats: FakeChat[] = [
  {
    ...{ id: messageChatIDs.images, title: "Tide photos", project: "lighthouse", age: 4 * day, isUnread: true },
    segments: [
      {
        agent: "codex",
        age: 4 * day,
        turns: [
          { prompt: "", images: [charts[0]], steps: [{ reply: "That is the tide of one spring day, with two high waters." }] },
          { prompt: "Which season has the highest water?", images: charts, steps: [{ reply: "All three reach the same height." }] },
        ],
      },
    ],
  },
  {
    ...{ id: messageChatIDs.longMessage, title: "Winter checks", project: "lighthouse", age: 5 * day },
    segments: [
      // Two other agents had it before.
      { agent: "antigravity", age: 7 * day, turns: [{ prompt: "When does winter start on the rock?", steps: [{ reply: "The first storm comes in the last week of October." }] }] },
      { agent: "codex", age: 6 * day, turns: [{ prompt: "Which room is the coldest?", steps: [{ reply: "The lamp room, by four degrees." }] }] },
      { agent: "claude", age: 5 * day, turns: [{ prompt: winterChecks, steps: [{ reply: "The list is in order. The oil comes first, because the boat can't land after the first storm." }] }] },
    ],
  },
  {
    ...{ id: messageChatIDs.replyPosition, title: "Beacon checks", project: "lighthouse", age: 6 * day },
    segments: [
      {
        agent: "codex",
        age: 6 * day,
        turns: Array.from({ length: 8 }, (_, index) => ({
          prompt: `Inspect beacon ${index + 1}.`,
          steps: [{ reply: `Beacon ${index + 1} is steady.` }],
        })),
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
