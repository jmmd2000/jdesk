import { helper } from "$lib/helper.svelte";
import type { SummaryWork } from "$lib/messages/replies";

/** The summaries that the helper is writing, for every window. */
class CurrentSummaryWork {
  private work = $state.raw<SummaryWork>({ chats: [], failed: [] });

  async load(): Promise<void> {
    try {
      this.work = await helper.actions.readSummaryWork();
    } catch (error) {
      console.warn("What is being summed up didn't load", error);
    }
  }

  /** When the chat's summary was asked for, while it is not written yet. */
  askedAt(chatID: string): number | undefined {
    return this.work.chats.find(chat => chat.chat_id === chatID)?.asked_at;
  }

  /** Why the chat's last summary was not written. */
  problemOf(chatID: string): string | undefined {
    return this.work.failed.find(failed => failed.chat_id === chatID)?.reason;
  }
}

export const summaryWork = new CurrentSummaryWork();
