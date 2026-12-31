import { describeProblem } from "$lib/data/problems";
import { helper } from "$lib/helper.svelte";
import type { OutsideSessionRow } from "$lib/messages/rows";
import { FolderTrust } from "$lib/trust/folderTrust.svelte";

/** Brings a session from outside jdesk in. An agent can start for it, so its folder may have to be trusted first. */
export class SessionReader {
  readonly trust = new FolderTrust();
  isReading = $state(false);
  problem = $state<string | null>(null);

  /** Returns the ID of the session's chat, or null when it was not brought in. */
  async read({ id, folder, agent }: OutsideSessionRow): Promise<string | null> {
    this.isReading = true;
    this.problem = null;
    try {
      return await this.trust.run(folder, agent, () => helper.actions.readOutside(id));
    } catch (error) {
      this.problem = `${describeProblem(error)}.`;
      return null;
    } finally {
      this.isReading = false;
    }
  }
}
