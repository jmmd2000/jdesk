import type { ApprovalOption } from "../../src/lib/messages/rows.ts";

// What the made-up agents ask approval for, by the words in a message.

export interface ApprovalRequest {
  command: string;
  /** The agent's own options when it is left out. */
  options?: ApprovalOption[];
  /** Now when it is left out. */
  askedAt?: number;
}

export const trimCommand = "npm run trim-lamp -- --wick 3";
export const bellCommand = "npm run ring-bell -- --times 2";

/** The end is far below the start, so a short box shows only the harmless part. */
export const longCommand = ["git status", ..."\n".repeat(29).split("\n"), "rm -rf ~/lighthouse/logs"].join("\n");

export const twinCommand = "npm run count-boats";
export const brokenCommand = "npm run fold-boats";

/** Two of the options have one ID, so an answer with it could mean either. */
const twinOptions: ApprovalOption[] = [
  { optionId: "go", name: "Yes", kind: "allow_once" },
  { optionId: "go", name: "Not yet", kind: "reject_once" },
];

const requests: Record<string, ApprovalRequest[]> = {
  "two commands": [{ command: trimCommand }, { command: bellCommand }],
  "long command": [{ command: longCommand }],
  "twin command": [{ command: twinCommand, options: twinOptions }],
  // No date is this far away, so the time can't be drawn.
  "broken command": [{ command: brokenCommand, askedAt: 1e20 }],
  command: [{ command: trimCommand }],
};

/** The requests of the first words that the message holds, and none when it holds none of them. */
export function findRequests(text: string): ApprovalRequest[] {
  const words = Object.keys(requests).find(candidate => text.includes(candidate));
  return words === undefined ? [] : requests[words];
}
