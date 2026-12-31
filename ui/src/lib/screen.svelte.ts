import { MediaQuery } from "svelte/reactivity";

/** The same width as in the stylesheets. */
const phoneScreen = new MediaQuery("(width < 720px)");
/** The same width as in the stylesheets. */
const narrowScreen = new MediaQuery("(width < 1100px)");

export const screen = {
  /** Whether there is room for one column only. */
  get isPhone(): boolean {
    return phoneScreen.current;
  },
  /** Whether there is no room for a dock on both sides of the main area. */
  get isNarrow(): boolean {
    return narrowScreen.current;
  },
};
