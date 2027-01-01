import { helper } from "$lib/helper.svelte";

/** The helper ends an agent that gets no message two minutes after it was last asked for. */
const askAgainAfter = 60_000;

/** Has the helper start an agent while its message is typed, so that the message doesn't wait for the start. */
export class AheadStart {
  private lastKey: string | null = null;
  private lastAsked = 0;

  /** Call it at each change of the text. `key` names what is started, so that another choice is asked for at once. */
  ask(key: string, start: () => Promise<void>): void {
    const isRecent = performance.now() - this.lastAsked < askAgainAfter;
    if (!helper.offers("aheadStart") || (key === this.lastKey && isRecent)) return;
    this.lastKey = key;
    this.lastAsked = performance.now();
    // Sending starts the agent too, and says what is wrong when that fails.
    start().catch(() => undefined);
  }
}
