import { resolve } from "$app/paths";
import type { ArtefactRow } from "$lib/messages/rows";

/** An artefact beside its chat. Without a position it shows the newest version, also when a newer one is made. */
export function artefactAddress(artefact: ArtefactRow, position?: number): string {
  return `${resolve("/chat/[id]", { id: artefact.chat_id })}?${parameters(artefact.id, position)}`;
}

export function galleryAddress(id: string, position?: number): string {
  return `${resolve("/artefacts")}?${parameters(id, position)}`;
}

function parameters(id: string, position?: number): URLSearchParams {
  return new URLSearchParams({ artefact: id, ...(position === undefined ? {} : { version: String(position) }) });
}
