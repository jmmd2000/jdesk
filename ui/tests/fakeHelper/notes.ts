import { chatIDs } from "./chats.ts";
import type { Agent } from "../../src/lib/messages/rows.ts";
import type { FakeRecord } from "./record.ts";

// Made-up notes, with and without the sections a note is asked for.

const minute = 60_000;

const alertsNote = `## Done
The alert queue and the sender. 42 tests pass.

## Decided
Three tries, then stop.

## Left
A test for a lost connection. The migration on \`lighthouse_test\`.`;

const namesNote = `The names in both lists agree up to station 60.

I compared them one by one, and changed only \`stations.json\`. The list on paper has two more stations that nobody has written up.`;

/** What an agent writes when it is asked for a note. */
export const writtenNote = `## Done
The log service. It writes every hour, and when the lamp goes out.

## Decided
- One file for each month
- The key stays out of the repo

## Left
A page that shows the log.`;

export function saveNote(record: FakeRecord, id: string, chatID: string, note: { raw: string; writtenAt: number; agent?: Agent }): void {
  const { project_id, agent } = record.findChat(chatID);
  record.save({ table: "note", row: { id, chat_id: chatID, project_id, agent: note.agent ?? agent ?? "claude", raw: note.raw, written_at: note.writtenAt } });
}

export function fillNotes(record: FakeRecord, now: number): void {
  saveNote(record, "note-alerts", chatIDs.tideAlerts, { raw: alertsNote, agent: "claude", writtenAt: now - 7 * minute });
  saveNote(record, "note-names", chatIDs.long, { raw: namesNote, writtenAt: now - 2 * 24 * 60 * minute });
}
