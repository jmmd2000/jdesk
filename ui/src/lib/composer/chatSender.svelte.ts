import type { NewMessage } from "$lib/data/helperActions";
import { hasCode } from "$lib/data/problems";
import { helper } from "$lib/helper.svelte";
import type { ChatRow } from "$lib/messages/rows";
import { whileWorking } from "$lib/preferences.svelte";
import { FolderTrust } from "$lib/trust/folderTrust.svelte";
import { AheadStart } from "./aheadStart";
import type { Draft } from "./drafts.svelte";

/** Sends the user's messages to one chat, from its message box or from another place. `SendObstacles` shows what holds one up. */
export class ChatSender {
  readonly trust = new FolderTrust();
  /** Another program had the chat open when the last message was sent. */
  isRefused = $state(false);
  private readonly aheadStart = new AheadStart();

  /** `draft` gives each message its ID, so one that is sent again is taken once. */
  constructor(
    private readonly findChat: () => ChatRow,
    private readonly draft: Draft
  ) {}

  /** Has the agent of a chat that sleeps start while the user types. Only a place where a message is typed calls it. */
  startAhead(): void {
    const { id, state } = this.findChat();
    if (state === "idle") this.aheadStart.ask(id, () => helper.actions.wakeChat(id));
  }

  /** Sending can wake a sleeping chat, and its folder is checked again at each start. */
  async startTurn(action: () => Promise<void>, onRefused?: () => void): Promise<boolean> {
    const { folder, agent } = this.findChat();
    if (agent === null) {
      await action();
      return true;
    }
    const isDone = await this.trust.run(
      folder,
      agent,
      async () => {
        await action();
        return true;
      },
      onRefused
    );
    return isDone !== null;
  }

  /**
   * Returns false when the message was not sent and there is nothing to say about it. `isOtherWay` asks for what the setting for a message to a
   * working agent does not say.
   */
  async send(message: NewMessage, isOtherWay = false, promptID = this.draft.promptID(message)): Promise<boolean> {
    this.isRefused = false;
    const into_turn = (whileWorking.current === "now") !== isOtherWay;
    try {
      return await this.startTurn(
        () => helper.actions.sendPrompt(this.findChat().id, { ...message, prompt_id: promptID, into_turn }),
        () => {
          const attempt = this.draft.sending;
          if (attempt?.id === promptID) this.draft.putBack(attempt, true);
        }
      );
    } catch (error) {
      if (!hasCode(error, "open_elsewhere")) throw error;
      this.isRefused = true;
      return false;
    }
  }
}
