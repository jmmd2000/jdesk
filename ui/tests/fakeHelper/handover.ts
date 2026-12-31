import { createHash } from "node:crypto";
import type { HandoverPreview } from "../../src/lib/messages/replies.ts";
import type { Agent } from "../../src/lib/messages/rows.ts";
import { firstChoices, sessionOptions } from "./agents.ts";
import { ApiError } from "./apiError.ts";
import type { FakeRecord } from "./record.ts";

// The text of a handover, made from a chat's newest summary and its last messages, with made-up secrets taken out.

const recentMessages = 8;
const secret = /sk-example-\d+/g;
const speakers: Partial<Record<string, string>> = { user: "User", agent: "Agent" };

/** The text that goes in front of the next message of each chat that was handed over. */
const waitingTexts = new Map<string, string>();

function buildText(record: FakeRecord, chatID: string): string {
  const summary = record.list("summary").findLast(row => row.chat_id === chatID);
  const summaryTurnIDs = new Set(
    record
      .list("turn")
      .filter(turn => turn.kind === "summary")
      .map(turn => turn.id)
  );
  const messages = record
    .list("message")
    .filter(row => row.chat_id === chatID && row.subagent_id === null && speakers[row.role] !== undefined && !summaryTurnIDs.has(row.turn_id))
    .sort((first, second) => first.position - second.position)
    .slice(-recentMessages);
  const turns = messages.map(message => `${speakers[message.role]}: ${message.text}`).join("\n\n");
  return ["This chat was started with another agent. Carry on from here.", ...(summary ? [`# Summary\n\n${summary.raw}`] : []), `# Recent messages\n\n${turns}`].join("\n\n");
}

export function previewHandover(record: FakeRecord, chatID: string): HandoverPreview {
  if (record.findChat(chatID).state !== "idle") throw new ApiError("turn_running");
  const text = buildText(record, chatID);
  const shown = text.replace(secret, "[secret hidden]");
  return { text: shown, hidden_count: text.match(secret)?.length ?? 0, preview_id: createHash("sha256").update(shown).digest("hex") };
}

/** Starts a segment of the other agent. The text waits for the next message. */
export function handOver(record: FakeRecord, chatID: string, picked: { agent: Agent; model?: string | null; previewID: string }): void {
  const preview = previewHandover(record, chatID);
  if (preview.preview_id !== picked.previewID) throw new ApiError("preview_changed");
  const previous = record.findSegment(chatID);
  const { agent } = picked;
  const used = record.findChat(chatID).agents;
  const first = firstChoices(agent);
  waitingTexts.set(chatID, preview.text);
  record.save({
    table: "segment",
    row: {
      ...previous,
      id: `${chatID}-segment-${previous.position + 1}`,
      position: previous.position + 1,
      agent,
      options: sessionOptions(agent),
      commands: null,
      source: "live",
      fork_of: null,
      read_short: false,
      messages_only: false,
      started_at: Date.now(),
    },
  });
  record.updateChat(chatID, { agent, agents: [agent, ...used.filter(other => other !== agent)], ...first, model: picked.model ?? first.model });
}

export function holdText(chatID: string, text: string): void {
  waitingTexts.set(chatID, text);
}

export function takeText(chatID: string): string | undefined {
  const text = waitingTexts.get(chatID);
  waitingTexts.delete(chatID);
  return text;
}
