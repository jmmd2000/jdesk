import { untrack } from "svelte";
import { Pause } from "./pause.svelte";

const checkInterval = 100;
/** Less than 1, because a card can start or end between two pixels. */
const wholeCard = 0.98;

function placeOf(card: HTMLElement): string {
  const { x, y, width, height } = card.getBoundingClientRect();
  return [x, y, width, height].map(Math.round).join(" ");
}

/**
 * Holds the answers of a card back for a moment after it appears or moves, because a press can be on its way to what was there before.
 * Its keys work only while the whole card is in view and nothing outside it has the focus.
 */
export class AnswerGuard {
  private readonly pause = new Pause();
  /** A key can be the rest of a word that was typed somewhere else, so the keys have a pause of their own. */
  private readonly keyPause = new Pause();
  private isInView = $state(false);
  private isFocusFree = $state(true);
  private card: HTMLElement | null = null;
  private place = "";
  private isPressCounted = false;

  /** Whether an answer counts now. */
  get isReady(): boolean {
    return this.pause.isOver;
  }

  /** Whether a key counts now. */
  get hasKeys(): boolean {
    return this.isInView && this.isFocusFree && this.isReady && this.keyPause.isOver;
  }

  restart(): void {
    // A press that is under way was meant for what was there before.
    this.isPressCounted = false;
    this.pause.restart();
    this.keyPause.restart();
  }

  restartKeys(): void {
    this.keyPause.restart();
  }

  /** Follows the card, from the element it is attached to. */
  watch = (card: HTMLElement): (() => void) => {
    this.card = card;
    // What the check reads must not start the watch again, because that would end a pause without its end.
    untrack(() => this.check());
    const check = () => this.check();
    const timer = setInterval(check, checkInterval);
    const observer = new IntersectionObserver(entries => this.setInView(entries.at(-1)?.intersectionRatio ?? 0), { threshold: [0, wholeCard] });
    observer.observe(card);
    const startPress = () => {
      this.check();
      this.isPressCounted = this.isReady;
    };
    const restart = () => this.restart();
    // A key that is held down clicks the button that has the focus again and again.
    const ignoreHeldKey = (event: KeyboardEvent) => {
      if (event.target instanceof HTMLButtonElement && event.repeat && (event.key === "Enter" || event.key === " ")) event.preventDefault();
    };
    card.addEventListener("pointerdown", startPress);
    card.addEventListener("keydown", ignoreHeldKey);
    // A scroll event doesn't bubble.
    document.addEventListener("scroll", check, { capture: true, passive: true });
    document.addEventListener("visibilitychange", restart);
    return () => {
      clearInterval(timer);
      observer.disconnect();
      this.pause.stop();
      this.keyPause.stop();
      card.removeEventListener("pointerdown", startPress);
      card.removeEventListener("keydown", ignoreHeldKey);
      document.removeEventListener("scroll", check, { capture: true });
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
    return this.hasKeys;
  }

  private setInView(shownPart: number): void {
    const isInView = shownPart >= wholeCard;
    if (isInView && !this.isInView) this.restartKeys();
    this.isInView = isInView;
  }

  private check(): void {
    if (!this.card) return;
    const focused = document.activeElement;
    const isFocusFree = focused === null || focused === document.body || this.card.contains(focused);
    if (isFocusFree && !this.isFocusFree) this.restartKeys();
    this.isFocusFree = isFocusFree;

    const place = placeOf(this.card);
    if (place === this.place) return;
    this.place = place;
    this.restart();
  }
}
