import { page } from "$app/state";
import { helper } from "$lib/helper.svelte";
import type { ChatRow } from "$lib/messages/rows";

/** The chat in the main area, for the panels that are about it. */
export const openChat = {
  get row(): ChatRow | undefined {
    return helper.rows.findChat(page.params.id ?? "");
  },
};
