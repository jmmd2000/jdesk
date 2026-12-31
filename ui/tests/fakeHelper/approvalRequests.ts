import type { ApprovalOption } from "../../src/lib/messages/rows.ts";

// What the made-up agents ask approval for, by the words in a message.

export interface ApprovalRequest {
  command: string;
  /** The agent's own options when it is left out. */
  options?: ApprovalOption[];
}

export const trimCommand = "npm run trim-lamp -- --wick 3";
export const bellCommand = "npm run ring-bell -- --times 2";

const requests: Record<string, ApprovalRequest[]> = {
  "two commands": [{ command: trimCommand }, { command: bellCommand }],
  command: [{ command: trimCommand }],
};

/** The requests of the first words that the message holds, and none when it holds none of them. */
export function findRequests(text: string): ApprovalRequest[] {
  const words = Object.keys(requests).find(candidate => text.includes(candidate));
  return words === undefined ? [] : requests[words];
}
