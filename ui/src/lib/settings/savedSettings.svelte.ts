import { describeProblem } from "$lib/data/problems";
import { ConnectionLostError } from "$lib/data/rpcSocket";
import { helper } from "$lib/helper.svelte";
import type { McpServer, SavedSettings, Settings } from "$lib/messages/replies";

/** The settings and the MCP servers that the helper keeps for every window. They are held while another screen is open. */
class HelperSettings {
  saved = $state.raw<SavedSettings | null>(null);
  servers = $state.raw<McpServer[] | null>(null);
  problem = $state.raw<string | null>(null);

  /** False until the settings are there. */
  get hasSummaries(): boolean {
    return this.saved?.settings.summaries.is_on ?? false;
  }

  async load(): Promise<void> {
    try {
      this.saved = await helper.actions.readSettings();
      this.problem = null;
    } catch (error) {
      this.note(error);
    }
  }

  async loadServers(): Promise<void> {
    try {
      this.servers = await helper.actions.listServers();
      this.problem = null;
    } catch (error) {
      this.note(error);
    }
  }

  /** Shows the change at once, and takes it back when it was not saved. */
  async change(changed: Partial<Settings>): Promise<void> {
    const before = this.saved;
    if (!before) return;
    const settings = { ...before.settings, ...changed };
    this.saved = { ...before, settings };
    try {
      await helper.actions.saveSettings(settings);
      this.problem = null;
    } catch (error) {
      this.saved = before;
      this.problem = `Not saved. ${describeProblem(error)}.`;
    }
  }

  private note(error: unknown): void {
    // The next connection reads them again.
    if (!(error instanceof ConnectionLostError)) this.problem = `The settings didn't load. ${describeProblem(error)}.`;
  }
}

export const helperSettings = new HelperSettings();
