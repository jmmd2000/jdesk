import { describeProblem, hasCode } from "$lib/data/problems";

/** The state of one answer on its way to the helper. The first answer wins, so another window can be ahead of this one. */
export class Answering {
  isSending = $state(false);
  isLate = $state(false);
  problem = $state<string | null>(null);

  async send(answer: () => Promise<void>): Promise<void> {
    if (this.isSending) return;
    this.isSending = true;
    this.problem = null;
    try {
      await answer();
    } catch (error) {
      this.isLate = hasCode(error, "already_answered");
      this.problem = `${describeProblem(error)}.`;
      // An answer that was too late can't be sent again.
      if (this.isLate) return;
      this.isSending = false;
    }
  }
}
