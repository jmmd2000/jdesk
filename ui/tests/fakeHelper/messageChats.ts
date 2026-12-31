import type { FakeChat } from "./chats.ts";

// Chats with messages that need more room than a bubble gives them.

const day = 24 * 60 * 60_000;

export const messageChatIDs = { longMessage: "winter-checks" };

const checks = [
  ...["Fill the oil tank", "Trim the wicks", "Grease the turning gear", "Clean the lens", "Paint the rail", "Test the bell", "Dry the rope", "Seal the lower door"],
  ...["Count the spare glass", "Mend the stair light", "Oil the hinges", "Clear the gutters", "Check the chimney", "Label the shelves", "Write the log for the year"],
];

/** A message of more lines than are shown at first. */
const winterChecks = `Put these checks in the order in which they have to happen before winter:

${checks.map((check, index) => `${index + 1}. ${check}`).join("\n")}

Say which of them need two people.`;

export const messageChats: FakeChat[] = [
  {
    ...{ id: messageChatIDs.longMessage, title: "Winter checks", project: "lighthouse", age: 5 * day },
    segments: [
      { agent: "claude", age: 5 * day, turns: [{ prompt: winterChecks, steps: [{ reply: "The list is in order. The oil comes first, because the boat can't land after the first storm." }] }] },
    ],
  },
];
