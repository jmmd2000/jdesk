import { Pause } from "./pause.svelte";

const checkInterval = 100;

function placeOf(card: HTMLElement): string {
  const { x, y, width, height } = card.getBoundingClientRect();
  return [x, y, width, height].map(Math.round).join(" ");
}

/** Holds the answers of a card back for a moment after it appears or moves, because a press can be on its way to what was there before. */
export class AnswerGuard {
  private readonly pause = new Pause();
  private card: HTMLElement | null = null;
  private place = "";
  private isPressCounted = false;

  /** Whether an answer counts now. */
  get isReady(): boolean {
    return this.pause.isOver;
  }

  restart(): void {
    this.pause.restart();
  }

  /** Follows the card, from the element it is attached to. */
  watch = (card: HTMLElement): (() => void) => {
    this.card = card;
    this.place = placeOf(card);
    this.restart();
    const timer = setInterval(() => this.check(), checkInterval);
    const startPress = () => {
      this.check();
      this.isPressCounted = this.isReady;
    };
    const restart = () => this.restart();
    // A key that is held down clicks the button that has the focus again and again.
    const ignoreHeldKey = (event: KeyboardEvent) => {
      if (event.repeat && (event.key === "Enter" || event.key === " ")) event.preventDefault();
    };
    card.addEventListener("pointerdown", startPress);
    card.addEventListener("keydown", ignoreHeldKey);
    document.addEventListener("visibilitychange", restart);
    return () => {
      clearInterval(timer);
      this.pause.stop();
      card.removeEventListener("pointerdown", startPress);
      card.removeEventListener("keydown", ignoreHeldKey);
      document.removeEventListener("visibilitychange", restart);
    };
  };

  /** Whether a click counts. One made with a pointer has to start on the card after the pause as well as end there. */
  allowsClick(event: MouseEvent): boolean {
    this.check();
    const isWithPointer = event.detail > 0;
    const isCounted = this.isReady && (!isWithPointer || this.isPressCounted);
    this.isPressCounted = false;
    return isCounted;
  }

  allowsKey(): boolean {
    this.check();
    return this.isReady;
  }

  private check(): void {
    if (!this.card) return;
    const place = placeOf(this.card);
    if (place === this.place) return;
    this.place = place;
    this.restart();
  }
}
