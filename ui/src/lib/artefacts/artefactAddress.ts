import { resolve } from "$app/paths";
import type { ArtefactRow } from "$lib/messages/rows";

/** An artefact beside its chat. Without a position it shows the newest version, also when a newer one is made. */
export function artefactAddress(artefact: ArtefactRow, position?: number): string {
  const parameters = new URLSearchParams({ artefact: artefact.id, ...(position === undefined ? {} : { version: String(position) }) });
  return `${resolve("/chat/[id]", { id: artefact.chat_id })}?${parameters}`;
}
