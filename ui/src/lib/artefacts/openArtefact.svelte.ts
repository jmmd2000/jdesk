import { page } from "$app/state";
import type { Artefact } from "$lib/data/rowStore";
import { helper } from "$lib/helper.svelte";

/** The artefact that the page's address names, when it is one of the open chat's. */
export const openArtefact = {
  get isWanted(): boolean {
    return page.url.searchParams.has("artefact");
  },
  get artefact(): Artefact | undefined {
    const chatID = page.params.id;
    if (!chatID || helper.rows.findPartStatus("artefacts", chatID) !== "ready") return undefined;
    return helper.rows.chatArtefacts(chatID).find(({ row }) => row.id === page.url.searchParams.get("artefact"));
  },
  /** As it is in the address. */
  get position(): string | null {
    return page.url.searchParams.get("version");
  },
};
