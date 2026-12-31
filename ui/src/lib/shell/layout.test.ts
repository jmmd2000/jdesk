import fc from "fast-check";
import { describe, expect, test } from "vitest";
import {
  columnPanels,
  dockSides,
  findDock,
  firstLayout,
  hidePanel,
  isDockShown,
  movePanel,
  panelIDs,
  readLayout,
  setDockOpen,
  setFolded,
  showPanel,
  shownPanels,
  stepPanel,
  savedPart,
  type Layout,
  setColumnWidth,
  fitColumns,
  leastChatWidth,
  widthLimits,
} from "./layout";

/** Panels of the right dock moved to the bottom, in the order given. */
function bottomLayout(...panels: ("usage" | "subagents" | "changes" | "artefacts" | "summary" | "mcp")[]): Layout {
  return panels.reduce((layout, panel) => movePanel(layout, panel, "bottom", null), firstLayout);
}

describe("moving", () => {
  test("a panel goes to the end of another dock, or in front of a panel there", () => {
    expect(movePanel(firstLayout, "usage", "left", null).docks.left.panels).toEqual(["chats", "usage"]);
    expect(movePanel(firstLayout, "usage", "left", "chats").docks.left.panels).toEqual(["usage", "chats"]);
  });

  test("a panel moved to a closed dock opens it", () => {
    expect(isDockShown(movePanel(firstLayout, "usage", "bottom", null), "bottom")).toBe(true);
  });

  test("the right and bottom docks close when their last panel leaves or is hidden, and the left one stays", () => {
    expect(isDockShown(bottomLayout("usage"), "right")).toBe(true);
    expect(isDockShown(bottomLayout("usage", "subagents", "changes", "artefacts", "summary", "mcp"), "right")).toBe(false);
    expect(isDockShown(hidePanel(bottomLayout("usage"), "usage"), "bottom")).toBe(false);
    expect(isDockShown(movePanel(firstLayout, "chats", "right", null), "left")).toBe(true);
  });

  test("a step changes places with the next panel that is shown, past a hidden one", () => {
    const layout = (["subagents", "changes", "artefacts", "summary", "mcp"] as const).reduce(hidePanel, movePanel(firstLayout, "chats", "right", null));
    const list = shownPanels(layout, "right");
    expect(shownPanels(stepPanel(layout, "usage", list, 1), "right")).toEqual(["chats", "usage"]);
    expect(shownPanels(stepPanel(layout, "chats", list, -1), "right")).toEqual(["chats", "usage"]);
  });

  test("a step at the end of the list changes nothing", () => {
    expect(stepPanel(firstLayout, "changes", ["usage", "changes"], 1)).toBe(firstLayout);
    expect(stepPanel(firstLayout, "usage", ["usage", "changes"], -1)).toBe(firstLayout);
  });

  test("a step up a phone's column past the edge of a dock joins the dock above", () => {
    const layout = bottomLayout("changes");
    const stepped = stepPanel(layout, "changes", columnPanels(layout), -1);
    expect(columnPanels(stepped)).toEqual(["usage", "subagents", "artefacts", "summary", "changes", "mcp"]);
    expect(findDock(stepped, "changes")).toBe("right");
  });
});

test("a hidden panel comes back where it was, in an open dock", () => {
  const hidden = setDockOpen(hidePanel(firstLayout, "usage"), "right", false);
  const shown = showPanel(hidden, "usage");
  expect(shownPanels(shown, "right")).toEqual(["usage", "subagents", "changes", "artefacts", "summary", "mcp"]);
  expect(isDockShown(shown, "right")).toBe(true);
});

describe("a saved layout", () => {
  const closed = { is_open: false, panels: [], width: null };

  test("a panel that no longer exists is dropped, and one that is not named goes to its first dock", () => {
    const layout = readLayout({
      docks: { left: closed, right: closed, bottom: { is_open: true, panels: ["weather", "usage"], width: null } },
      folded: ["weather"],
      hidden: ["weather", "changes"],
      projects: ["garden"],
      artefact_width: null,
    });
    expect(layout.docks.bottom.panels).toEqual(["usage"]);
    expect(layout.docks.left.panels).toEqual(["chats"]);
    expect(layout.docks.right.panels).toEqual(["subagents", "changes", "artefacts", "summary", "mcp"]);
    expect(layout.folded).toEqual([]);
    expect(layout.hidden).toEqual(["changes"]);
  });

  test("the order in a dock is kept, and a panel named twice stays in the first dock", () => {
    const layout = readLayout({
      docks: { left: { is_open: true, panels: ["changes", "chats"], width: null }, right: { is_open: true, panels: ["usage", "changes"], width: null }, bottom: closed },
      folded: [],
      hidden: [],
      projects: [],
      artefact_width: null,
    });
    expect(layout.docks.left.panels).toEqual(["changes", "chats"]);
    expect(layout.docks.right.panels).toEqual(["usage", "subagents", "artefacts", "summary", "mcp"]);
  });
});

describe("any sequence of changes", () => {
  const panel = fc.constantFrom(...panelIDs);
  const side = fc.constantFrom(...dockSides);
  const isOn = fc.boolean();
  const step = fc.constantFrom<1 | -1>(1, -1);
  const change = fc.oneof(
    fc.tuple(panel, side, fc.option(panel)).map(
      ([moved, to, before]) =>
        (layout: Layout) =>
          movePanel(layout, moved, to, before)
    ),
    fc.tuple(panel, step).map(
      ([moved, by]) =>
        (layout: Layout) =>
          stepPanel(layout, moved, shownPanels(layout, findDock(layout, moved)), by)
    ),
    fc.tuple(panel, step).map(
      ([moved, by]) =>
        (layout: Layout) =>
          stepPanel(layout, moved, columnPanels(layout), by)
    ),
    fc.tuple(panel, isOn).map(
      ([folded, isFolded]) =>
        (layout: Layout) =>
          setFolded(layout, folded, isFolded)
    ),
    panel.map(hidden => (layout: Layout) => hidePanel(layout, hidden)),
    panel.map(shown => (layout: Layout) => showPanel(layout, shown)),
    fc.tuple(side, isOn).map(
      ([toggled, isOpen]) =>
        (layout: Layout) =>
          setDockOpen(layout, toggled, isOpen)
    )
  );

  test("leaves every panel in one dock or hidden, and saving it and reading it back changes nothing", () => {
    fc.assert(
      fc.property(fc.array(change, { maxLength: 40 }), changes => {
        const layout = changes.reduce((current, apply) => apply(current), firstLayout);
        const shown = dockSides.flatMap(dockSide => shownPanels(layout, dockSide));
        expect([...shown, ...layout.hidden].toSorted()).toEqual(panelIDs.toSorted());
        expect(dockSides.flatMap(dockSide => layout.docks[dockSide].panels).toSorted()).toEqual(panelIDs.toSorted());
        const read = readLayout(layout);
        expect(read.docks).toEqual(layout.docks);
        expect(read.folded).toEqual(layout.folded.toSorted((first, second) => panelIDs.indexOf(first) - panelIDs.indexOf(second)));
      })
    );
  });
});

test("a panel that the helper has nothing for is left out, and keeps the place it was given", () => {
  const absent = readLayout(null, ["subagents"]);
  expect(shownPanels(absent, "right")).toEqual(["usage", "changes", "artefacts", "summary", "mcp"]);
  expect(isDockShown(movePanel(absent, "subagents", "bottom", null), "bottom")).toBe(false);
  const saved = savedPart(movePanel(absent, "usage", "right", null));
  expect(Object.keys(saved)).toEqual(["docks", "folded", "hidden", "projects", "artefact_width"]);
  expect(shownPanels(readLayout(saved), "right")).toEqual(["subagents", "changes", "artefacts", "summary", "mcp", "usage"]);
});

describe("the widths beside the chat", () => {
  const withArtefact = { hasLeft: true, side: "artefact" } as const;
  const width = fc.option(fc.integer({ min: 1, max: 5000 }));
  const columns = fc.record({ hasLeft: fc.boolean(), side: fc.constantFrom("right", "artefact", null) });

  test("the chat keeps its least width, and no column goes under its own", () => {
    fc.assert(
      fc.property(width, width, columns, fc.integer({ min: 720, max: 4000 }), (left, sideWidth, { hasLeft, side }, windowWidth) => {
        const layout = setColumnWidth(setColumnWidth(firstLayout, "left", left), side ?? "right", sideWidth);
        const widths = fitColumns(layout, windowWidth, { hasLeft, side });
        expect(widths.left).toBeGreaterThanOrEqual(hasLeft ? 220 : 0);
        expect(widths.side).toBeGreaterThanOrEqual(side === "artefact" ? 320 : side === "right" ? 280 : 0);
        // Two docks fit beside the chat from 880 pixels on. The right one is not beside it in a window that is narrower.
        if (side === "right" && windowWidth < 880) return;
        const chatWidth = windowWidth - widths.left - widths.side;
        expect(chatWidth).toBeGreaterThanOrEqual(widths.coversChat ? 0 : leastChatWidth);
      })
    );
  });

  test("an artefact is dragged as far as the chat can give, and the width is cut only for a smaller window", () => {
    const first = fitColumns(firstLayout, 1440, withArtefact);
    expect(first).toEqual({ left: 280, side: 626, coversChat: false });
    const { most } = widthLimits("artefact", 1440, first);
    expect(most).toBe(780);
    const widest = setColumnWidth(firstLayout, "artefact", most);
    expect(fitColumns(widest, 1100, withArtefact).side).toBe(440);
    expect(fitColumns(widest, 1440, withArtefact).side).toBe(780);
  });

  test("the left dock gives way after the artefact, and the artefact lies over the chat when both can't fit", () => {
    expect(fitColumns(firstLayout, 940, withArtefact)).toEqual({ left: 240, side: 320, coversChat: false });
    expect(fitColumns(firstLayout, 800, withArtefact)).toEqual({ left: 280, side: 520, coversChat: true });
  });

  test("a panel that is moved to a dock leaves its width", () => {
    expect(movePanel(setColumnWidth(firstLayout, "right", 400), "chats", "right", null).docks.right.width).toBe(400);
  });
});
