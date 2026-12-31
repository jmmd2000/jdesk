import type { PickedModel } from "$lib/chats/models";
import { describeProblem, hasCode } from "$lib/data/problems";
import { helper } from "$lib/helper.svelte";
import type { HandoverPreview } from "$lib/messages/replies";

/** One chat's handover to a model of another agent. The text is shown first, and only that text can be agreed to. */
export class Handover {
  picked = $state.raw<PickedModel | null>(null);
  /** Null until the helper has made it. */
  preview = $state.raw<HandoverPreview | null>(null);
  problem = $state.raw<string | null>(null);
  isSending = $state(false);

  constructor(private readonly chatID: string) {}

  async open(picked: PickedModel): Promise<void> {
    this.picked = picked;
    this.preview = null;
    this.problem = null;
    await this.load(picked);
  }

  close(): void {
    this.picked = null;
  }

  async confirm(): Promise<void> {
    const { picked, preview } = this;
    if (!picked || !preview || this.isSending) return;
    this.isSending = true;
    this.problem = null;
    try {
      await helper.actions.handOver(this.chatID, picked, preview.preview_id);
      this.close();
    } catch (error) {
      this.problem = `${describeProblem(error)}.`;
      if (hasCode(error, "preview_changed")) await this.load(picked);
    } finally {
      this.isSending = false;
    }
  }

  private async load(picked: PickedModel): Promise<void> {
    try {
      const preview = await helper.actions.previewHandover(this.chatID, picked);
      // Another model was picked meanwhile, or the card was closed.
      if (this.picked === picked) this.preview = preview;
    } catch (error) {
      if (this.picked === picked) this.problem = `${describeProblem(error)}.`;
    }
  }
}
