import type { PageEvent, PageKind, PageLine } from "$lib/generated/api";

const minute = 60_000;
/** Lines that come together go out in one request. */
const joinFor = 1_000;
/** The helper takes no more at once, and no more wait in the page. */
export const mostWaiting = 20;
export const mostInAMinute = 60;

interface PageLogOptions {
  /** Fails while the helper can't be reached. */
  send: (lines: PageLine[]) => Promise<void>;
  /** The kind of page that is open now. */
  readPage: () => PageKind;
}

/** Keeps the lines for the helper's log until they can go out. A line that comes again within a minute goes out once more, with a count. */
export class PageLog {
  private readonly waiting = new Map<string, PageLine>();
  /** When each line was sent last. */
  private readonly sentAt = new Map<string, number>();
  private timer: ReturnType<typeof setTimeout> | undefined;

  constructor(private readonly options: PageLogOptions) {}

  note(event: PageEvent, at = Date.now(), page = this.options.readPage()): void {
    this.keep({ at, page, event, count: 1 });
    this.sendIn(joinFor);
  }

  /** Sends what can go out now. It is called for each new connection too. */
  async flush(): Promise<void> {
    clearTimeout(this.timer);
    this.timer = undefined;
    const now = performance.now();
    for (const [key, time] of this.sentAt) if (now - time >= minute) this.sentAt.delete(key);
    const room = Math.min(mostWaiting, mostInAMinute - this.sentAt.size);
    const lines = [...this.waiting].filter(([key]) => !this.sentAt.has(key)).slice(0, room);
    if (lines.length > 0) {
      for (const [key] of lines) {
        this.waiting.delete(key);
        this.sentAt.set(key, now);
      }
      try {
        await this.options.send(lines.map(([, line]) => line));
      } catch {
        // They wait for the next connection.
        for (const [key, line] of lines) {
          this.sentAt.delete(key);
          this.keep(line);
        }
        return;
      }
    }
    if (this.waiting.size > 0) this.sendIn(minute);
  }

  private keep(line: PageLine): void {
    const key = JSON.stringify([line.page, line.event]);
    const same = this.waiting.get(key);
    if (same) this.waiting.set(key, { ...same, at: Math.min(same.at, line.at), count: same.count + line.count });
    else if (this.waiting.size < mostWaiting) this.waiting.set(key, line);
  }

  private sendIn(time: number): void {
    this.timer ??= setTimeout(() => void this.flush(), time);
  }
}
