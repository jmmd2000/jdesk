import { describeProblem } from "$lib/data/problems";
import { helper } from "$lib/helper.svelte";
import type { FoundText } from "$lib/messages/replies";

/** What is typed in Find, and the messages that hold it. */
class Search {
  text = $state("");
  /** Null until the first answer for a new search. The last answer stays while the text is still being typed. */
  found = $state.raw<FoundText | null>(null);
  problem = $state<string | null>(null);

  async find(text: string): Promise<void> {
    const isWanted = () => this.text.trim() === text;
    try {
      const found = await helper.actions.findText(text);
      if (!isWanted()) return;
      this.found = found;
      this.problem = null;
    } catch (error) {
      if (!isWanted()) return;
      this.found = null;
      this.problem = `The messages weren't searched. ${describeProblem(error)}.`;
    }
  }
}

export const search = new Search();
