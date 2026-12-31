/** How long a message stays, in milliseconds. */
const shownTime = 6_000;

export interface PassingMessage {
  text: string;
  action?: { label: string; run: () => void };
}

/** One short message about what was just done, with a way to take it back. It goes by itself, and a new one takes its place. */
class PassingMessages {
  current = $state.raw<PassingMessage | null>(null);
  private timer: ReturnType<typeof setTimeout> | undefined;

  show(message: PassingMessage): void {
    this.current = message;
    this.release();
  }

  close(): void {
    clearTimeout(this.timer);
    this.current = null;
  }

  /** The message stays while it is pointed at or has the focus. */
  hold(): void {
    clearTimeout(this.timer);
  }

  /** The time starts from the beginning. */
  release(): void {
    clearTimeout(this.timer);
    this.timer = setTimeout(() => this.close(), shownTime);
  }
}

export const passingMessages = new PassingMessages();
