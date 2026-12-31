import { chatIDs } from "./chats.ts";
import type { Agent } from "../../src/lib/messages/rows.ts";
import type { FakeRecord } from "./record.ts";

// Made-up summaries, with and without the sections a summary is asked for.

const minute = 60_000;

const alertsSummary = `## Done
The alert queue and the sender. 42 tests pass.

## Decided
Three tries, then stop.

## Left
A test for a lost connection. The migration on \`lighthouse_test\`.`;

const namesSummary = `The names in both lists agree up to station 60.

I compared them one by one, and changed only \`stations.json\`. The list on paper has two more stations that nobody has written up.`;

/** What an agent writes when it is asked for a summary. */
export const writtenSummary = `## Done
The log service. It writes every hour, and when the lamp goes out.

## Decided
- One file for each month
- The key stays out of the repo

## Left
A page that shows the log.`;

export function saveSummary(record: FakeRecord, id: string, chatID: string, summary: { raw: string; writtenAt: number; agent?: Agent }): void {
  const { project_id, agent } = record.findChat(chatID);
  record.save({ table: "summary", row: { id, chat_id: chatID, project_id, agent: summary.agent ?? agent ?? "claude", raw: summary.raw, written_at: summary.writtenAt } });
}

export function fillSummaries(record: FakeRecord, now: number): void {
  saveSummary(record, "summary-alerts", chatIDs.tideAlerts, { raw: alertsSummary, agent: "claude", writtenAt: now - 7 * minute });
  saveSummary(record, "summary-names", chatIDs.long, { raw: namesSummary, writtenAt: now - 2 * 24 * 60 * minute });
}
