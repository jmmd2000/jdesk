import type { Artefact } from "$lib/data/rowStore";
import type { ToolCallRow } from "$lib/messages/rows";

/** A call that wrote to an artefact. */
export interface ArtefactWrite {
  artefactID: string;
  /** The file, as the call names it. */
  location: string;
  isNew: boolean;
}

/** What each call wrote to artefacts, by the call's ID. A call that wrote to none is left out. */
export type ArtefactWrites = ReadonlyMap<string, ArtefactWrite[]>;

/** Finds the edits of a turn that wrote to an artefact, from the calls in their order. The first one to a file that is new in the turn made it. */
export function findArtefactWrites(turnID: string, toolCalls: ToolCallRow[], artefacts: Artefact[]): ArtefactWrites {
  const writes = new Map<string, ArtefactWrite[]>();
  for (const { row, versions } of artefacts) {
    let isNew = versions[0].turn_id === turnID;
    // The folder of the chat's artefacts is `artefacts/<chat>` in the helper's own folder, which the interface doesn't know.
    const ending = `/artefacts/${row.chat_id}/${row.path}`;
    for (const toolCall of toolCalls) {
      const location = toolCall.kind === "edit" ? toolCall.locations.find(path => path.endsWith(ending)) : undefined;
      if (location === undefined) continue;
      writes.set(toolCall.id, [...(writes.get(toolCall.id) ?? []), { artefactID: row.id, location, isNew }]);
      isNew = false;
    }
  }
  return writes;
}
