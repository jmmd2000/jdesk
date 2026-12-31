/**
 * One choice of how the interface looks or behaves. This browser keeps it. With an `attribute`, the stylesheets read it from the page's
 * root, and the start script in `app.html` puts it there before the first paint.
 */
class Preference<Value extends string> {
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
