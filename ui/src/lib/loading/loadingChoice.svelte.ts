export const loadingStyles = ["agent", "tide", "sand"] as const;
export type LoadingStyle = (typeof loadingStyles)[number];
/** `mix` takes the next one each time. */
export type LoadingChoice = LoadingStyle | "mix";

const storageKey = "loading";

function readStored(): LoadingChoice {
  const stored = localStorage.getItem(storageKey);
  return stored === "tide" || stored === "sand" || stored === "mix" ? stored : "agent";
}

/** How a chat looks while it loads. This browser keeps the choice. */
class LoadingStyleChoice {
  current = $state(readStored());
  #count = 0;

  pick(choice: LoadingChoice): void {
    this.current = choice;
    localStorage.setItem(storageKey, choice);
  }

  /** The style for the next chat that loads. */
  next(): LoadingStyle {
    return this.current === "mix" ? loadingStyles[this.#count++ % loadingStyles.length] : this.current;
  }
}

export const loadingChoice = new LoadingStyleChoice();
