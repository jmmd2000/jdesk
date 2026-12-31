import { describeProblem } from "$lib/data/problems";
import { helper } from "$lib/helper.svelte";
import type { FoundText } from "$lib/messages/replies";
import { noFilters, type SearchFilters } from "./filters";

/** A text that is looked for, and the messages that hold it. */
export class Search {
  text = $state("");
  filters = $state.raw<SearchFilters>(noFilters);
  /** Null until the first answer for a new search. The last answer stays while the text is still being typed. */
  found = $state.raw<FoundText | null>(null);
  problem = $state<string | null>(null);

  async find(text: string, filters: SearchFilters): Promise<void> {
    const isWanted = () => this.text.trim() === text && this.filters === filters;
    try {
      const found = await helper.actions.findText(text, filters);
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

/** What is typed in Find. The search page has a search of its own. */
export const search = new Search();
