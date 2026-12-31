import { createSubscriber } from "svelte/reactivity";

const watchSeconds = createSubscriber(update => {
  const timer = setInterval(update, 1_000);
  return () => clearInterval(timer);
});

/** The time now. A component that reads it is drawn again every second. */
export const clock = {
  get now(): number {
    watchSeconds();
    return Date.now();
  },
  /** The start of this minute, for text that shows no seconds. */
  get minute(): number {
    return Math.floor(this.now / 60_000) * 60_000;
  },
};
