import { expect, test } from "vitest";
import { firstLayout, shownPanels } from "./layout";
import { chatPanels, emptyPanels } from "./panelContent";

const filled = { subagents: false, changes: true, artefacts: false, summary: false, mcp: false };

test("a chat's panel is empty until it has something or is asked for, and each keeps its place", () => {
  expect(emptyPanels(filled, [])).toEqual(["subagents", "artefacts", "summary", "mcp"]);
  expect(emptyPanels(filled, ["summary"])).toEqual(["subagents", "artefacts", "mcp"]);
  const shown = (panels: typeof filled) => shownPanels({ ...firstLayout, absent: emptyPanels(panels, []) }, "right");
  expect(shown(filled)).toEqual(["usage", "changes"]);
  expect(shown({ ...filled, subagents: true })).toEqual(["usage", "subagents", "changes"]);
});

test("a page without a chat has none of a chat's panels, also one that was asked for", () => {
  expect(emptyPanels(null, ["summary"])).toEqual([...chatPanels]);
});
