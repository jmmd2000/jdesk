import { Pause } from "$lib/requests/pause.svelte";

/** A key that is held down would press a button again after the pause. */
export function ignoreHeldKey(event: KeyboardEvent): void {
  if (event.repeat && (event.key === "Enter" || event.key === " ")) event.preventDefault();
}

/** Holds back a press on a button that has just become another one, because the press can be meant for the one before. */
export class PressGuard {
  private readonly pause = new Pause();
  private isPressCounted = false;

  get isReady(): boolean {
    return this.pause.isOver;
  }

  /** The button is another one from now on. A press that is under way doesn't count. */
  restart(): void {
    this.isPressCounted = false;
    this.pause.restart();
  }

  stop(): void {
    this.pause.stop();
  }

  startPress(): void {
    this.isPressCounted = this.isReady;
  }

  /** One made with a pointer has to start after the pause as well as end there. */
  allowsClick(event: MouseEvent): boolean {
    const isWithPointer = event.detail > 0;
    return this.isReady && (!isWithPointer || this.isPressCounted);
  }
}
