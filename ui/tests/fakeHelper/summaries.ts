import { chatIDs } from "./chats.ts";
import type { ProjectSummary, ProjectSummaryReply, ProjectUpdateCostReply, SummaryWorkReply } from "../../src/lib/generated/api.ts";
import type { FakeRecord } from "./record.ts";

// Made-up summaries, with and without the sections a summary is asked for.

const minute = 60_000;
const writingTime = 2_500;

const alertsSummary = `## Done
The alert queue and the sender. 42 tests pass.

## Decided
Three tries, then stop.

## Left
A test for a lost connection. The migration on \`lighthouse_test\`.`;

const namesSummary = `The names in both lists agree up to station 60.

I compared them one by one, and changed only \`stations.json\`. The list on paper has two more stations that nobody has written up.`;

/** What the summary model writes. */
const writtenSummary = `## Done
The log service. It writes every hour, and when the lamp goes out.

## Decided
- One file for each month
- The key stays out of the repo

## Left
A page that shows the log.`;

export function saveSummary(record: FakeRecord, id: string, chatID: string, summary: { raw: string; writtenAt: number; model?: string; parts?: number }): void {
  const { project_id } = record.findChat(chatID);
  const { raw, writtenAt, model = null, parts = 1 } = summary;
  record.save({ table: "summary", row: { id, chat_id: chatID, project_id, agent: "claude", model, parts, raw, written_at: writtenAt } });
}

export function fillSummaries(record: FakeRecord, now: number): void {
  saveSummary(record, "summary-alerts", chatIDs.tideAlerts, { raw: alertsSummary, model: "haiku", writtenAt: now - 7 * minute });
  saveSummary(record, "summary-names", chatIDs.long, { raw: namesSummary, model: "haiku", parts: 3, writtenAt: now - 2 * 24 * 60 * minute });
}

/** Writes the same summary for every chat, one after the other. */
export class FakeSummaries {
  private readonly record: FakeRecord;
  private readonly tellWork: () => void;
  private readonly asked: SummaryWorkReply["chats"] = [];
  /** When the summary of a project was asked for, and when it was made. */
  private readonly making = new Map<string, number>();
  private readonly made = new Map<string, number>();
  private count = 0;

  constructor(record: FakeRecord, tellWork: () => void) {
    this.record = record;
    this.tellWork = tellWork;
  }

  get work(): SummaryWorkReply {
    return { chats: this.asked, failed: [] };
  }

  /** Every project has the same text. One chat with newer turns is left until the first update. */
  ofProject(projectID: string): ProjectSummaryReply {
    const chats = this.record.list("chat").filter(chat => chat.project_id === projectID && !chat.child);
    const made = this.made.get(projectID);
    const [first, second] = chats;
    const summary: ProjectSummary | null = first
      ? {
          ...{ id: `${projectID}-${made ?? 0}`, project_id: projectID, agent: "claude", model: "haiku", written_at: made ?? Date.now() - 3 * 60 * minute },
          done: "- The lists are sorted by date\n- The tests run in half the time",
          chats: [
            { chat_id: first.id, summary_id: "one", decided: "- Three tries, then stop\n- The key stays out of the repo", left: "A test for a lost connection." },
            ...(second ? [{ chat_id: second.id, summary_id: "two", decided: "One file for each month.", left: "" }] : []),
          ],
        }
      : null;
    return { summary, uncovered_chats: made === undefined ? 2 : 0, asked_at: this.making.get(projectID) ?? null, problem: null };
  }

  costOf(projectID: string): ProjectUpdateCostReply {
    return this.made.has(projectID) ? { chats: 0, turns: 1 } : { chats: 2, turns: 3 };
  }

  updateProject(projectID: string): void {
    this.making.set(projectID, Date.now());
    this.tellWork();
    setTimeout(() => {
      this.making.delete(projectID);
      this.made.set(projectID, Date.now());
      this.tellWork();
    }, writingTime);
  }

  write(chatID: string): void {
    if (this.asked.some(chat => chat.chat_id === chatID)) return;
    this.asked.push({ chat_id: chatID, asked_at: Date.now() });
    this.tellWork();
    if (this.asked.length === 1) setTimeout(() => this.finish(), writingTime);
  }

  private finish(): void {
    const chat = this.asked.shift();
    this.count += 1;
    if (chat) saveSummary(this.record, `written-${this.count}`, chat.chat_id, { raw: writtenSummary, model: "haiku", writtenAt: Date.now() });
    this.tellWork();
    if (this.asked.length > 0) setTimeout(() => this.finish(), writingTime);
  }
}
