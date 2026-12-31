import { MediaQuery } from "svelte/reactivity";

/** The same width as in the stylesheets. */
const phoneScreen = new MediaQuery("(width < 720px)");

export const screen = {
  /** Whether there is room for one column only. */
  get isPhone(): boolean {
    return phoneScreen.current;
  },
};
