/** A press this soon after something changed was meant for what was there before. */
const pauseLength = 500;

/** A short time in which nothing is answered. */
export class Pause {
  isOver = $state(false);
  private timer: ReturnType<typeof setTimeout> | undefined;

  /** Starts the pause, or starts it again from the beginning. */
  restart(): void {
    clearTimeout(this.timer);
    this.isOver = false;
    this.timer = setTimeout(() => (this.isOver = true), pauseLength);
  }

  stop(): void {
    clearTimeout(this.timer);
  }
}
