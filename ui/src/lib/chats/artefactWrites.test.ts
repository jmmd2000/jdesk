import { expect, test } from "vitest";
import type { Artefact } from "$lib/data/rowStore";
import type { ToolCallRow } from "$lib/messages/rows";
import { findArtefactWrites } from "./artefactWrites";
import { summariseToolCalls } from "./toolSummary";
import { workBlocks } from "./workStrip";

const folder = "/data/artefacts/chat";

function call(id: string, kind: string, ...locations: string[]): ToolCallRow {
  return { id, kind, locations, started_at: 0, ended_at: 1 } as ToolCallRow;
}

/** An artefact whose first version is from this turn. */
function artefact(path: string, turnID: string): Artefact {
  return { row: { id: path, chat_id: "chat", path }, versions: [{ turn_id: turnID }] } as Artefact;
}

function describeTurn(calls: ToolCallRow[], artefacts: Artefact[]): string {
  return summariseToolCalls(calls, findArtefactWrites("now", calls, artefacts)).join(", ");
}

test("an artefact is made once, and one from an earlier turn is changed", () => {
  const calls = [call("1", "read", "/work/a"), call("2", "edit", `${folder}/new.html`), call("3", "edit", `${folder}/new.html`), call("4", "edit", `${folder}/old.html`)];
  const artefacts = [artefact("new.html", "now"), artefact("old.html", "before")];
  expect(describeTurn(calls, artefacts)).toBe("Read 1 file, made an artefact, changed an artefact");
  // Between two texts there can be only the second write.
  expect(summariseToolCalls([calls[2]], findArtefactWrites("now", calls, artefacts))).toEqual(["Changed an artefact"]);
  expect(workBlocks(calls, 1, findArtefactWrites("now", calls, artefacts)).map(block => block.work)).toEqual(["read", "artefact", "artefact", "artefact"]);
});

test("a file elsewhere with the same name is a file, also beside an artefact in one call", () => {
  const artefacts = [artefact("new.html", "now")];
  expect(describeTurn([call("1", "edit", "/work/new.html"), call("2", "edit", "/data/artefacts/other/new.html")], artefacts)).toBe("Edited 2 files");
  expect(describeTurn([call("1", "edit", `${folder}/new.html`, "/work/list.txt")], artefacts)).toBe("Edited 1 file, made an artefact");
});
