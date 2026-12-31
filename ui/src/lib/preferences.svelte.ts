import { MediaQuery } from "svelte/reactivity";

/**
 * One choice of how the interface looks or behaves. This browser keeps it. With an `attribute`, the stylesheets read it from the page's
 * root, and the start script in `app.html` puts it there before the first paint.
 */
export class Preference<Value extends string> {
  readonly #key: string;
  readonly #values: readonly Value[];
  readonly #attribute: string | null;
  current: Value;

  /** The first value is the one that holds until another is picked. */
  constructor(key: string, values: readonly [Value, ...Value[]], attribute: string | null = null) {
    this.#key = key;
    this.#values = values;
    this.#attribute = attribute;
    this.current = $state(this.#readStored());
  }

  #readStored(): Value {
    const stored = localStorage.getItem(this.#key);
    return this.#values.find(value => value === stored) ?? this.#values[0];
  }

  pick(value: Value): void {
    this.current = value;
    if (value === this.#values[0]) localStorage.removeItem(this.#key);
    else localStorage.setItem(this.#key, value);
    if (this.#attribute === null) return;
    if (value === this.#values[0]) delete document.documentElement.dataset[this.#attribute];
    else document.documentElement.dataset[this.#attribute] = value;
  }
}

/** What becomes of a message that is sent while an agent works: it goes into the turn, or waits for its end. */
export const whileWorking = new Preference("whileWorking", ["now", "wait"]);

/** What sends a message. With `controlEnter`, Enter alone starts a new line. */
export const sendKey = new Preference("sendKey", ["enter", "controlEnter"]);

/** The size of all text. The stylesheets multiply with it. */
export const textSize = new Preference("textSize", ["normal", "small", "large", "largest"], "textSize");

/** The height of the rows in lists, and the space between messages. */
export const density = new Preference("density", ["comfortable", "compact"], "density");

export const motion = new Preference("motion", ["system", "off"], "motion");

export const clouds = new Preference("clouds", ["on", "off"]);

/** Whether the agent's thoughts are open when a chat is drawn. */
export const thinking = new Preference("thinking", ["folded", "open"]);

export const codeLines = new Preference("codeLines", ["scroll", "wrap"], "codeLines");

const isMotionReduced = new MediaQuery("prefers-reduced-motion: reduce");

/** Whether nothing may move, by the setting here or that of the system. */
export const stillness = {
  get isStill(): boolean {
    return motion.current === "off" || isMotionReduced.current;
  },
};
