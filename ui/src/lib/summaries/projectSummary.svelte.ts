import { ConnectionLostError } from "$lib/data/rpcSocket";
import { helper } from "$lib/helper.svelte";
import type { ProjectSummaryState } from "$lib/messages/replies";

/** The summary of the project that a new chat starts in. */
export class ProjectSummaryView {
  private loaded = $state.raw<{ projectID: string; state: ProjectSummaryState } | null>(null);

  /** Undefined until it is loaded, and for a project with no chat to sum up. */
  of(projectID: string): ProjectSummaryState | undefined {
    if (this.loaded?.projectID !== projectID) return undefined;
    const { state } = this.loaded;
    return state.summary || state.uncovered_chats > 0 ? state : undefined;
  }

  async load(projectID: string): Promise<void> {
    try {
      this.loaded = { projectID, state: await helper.actions.readProjectSummary(projectID) };
    } catch (error) {
      if (!(error instanceof ConnectionLostError)) console.warn("The project's summary didn't load", error);
    }
  }
}
