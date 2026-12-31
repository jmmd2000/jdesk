import type { SavedLayout } from "$lib/messages/rows";

// Where each panel sits. A panel is always in the list of one dock, also while it is hidden, so it comes back where it was.

export const panelIDs = ["chats", "usage", "subagents", "changes", "artefacts", "summary", "mcp"] as const;
export type PanelID = (typeof panelIDs)[number];

/** In the order a phone shows their panels. */
export const dockSides = ["left", "right", "bottom"] as const;
export type DockSide = (typeof dockSides)[number];

export const panelTitles: Record<PanelID, string> = {
  ...{ chats: "Chats", usage: "Usage", subagents: "Subagents" },
  ...{ changes: "Changes", artefacts: "Artefacts", summary: "Summary", mcp: "MCP" },
};

export interface DockLayout {
  is_open: boolean;
  panels: PanelID[];
  /** In CSS pixels. Null for the width it starts with. */
  width: number | null;
}

export interface Layout {
  docks: Record<DockSide, DockLayout>;
  folded: PanelID[];
  hidden: PanelID[];
  /** The keys of the chat list's sections that were given a place, in order. */
  projects: string[];
  /** The panels that have nothing to show on this page. They keep their place, and are not part of what is saved. */
  absent: PanelID[];
}

export const firstLayout: Layout = {
  docks: {
    left: { is_open: true, panels: ["chats"], width: null },
    right: { is_open: true, panels: ["usage", "subagents", "changes", "artefacts", "summary", "mcp"], width: null },
    bottom: { is_open: false, panels: [], width: null },
  },
  folded: [],
  hidden: [],
  projects: [],
  absent: [],
};

/** Puts one value in for each dock. */
function mapDocks(docks: Layout["docks"], change: (dock: DockLayout, side: DockSide) => DockLayout): Layout["docks"] {
  return { left: change(docks.left, "left"), right: change(docks.right, "right"), bottom: change(docks.bottom, "bottom") };
}

/**
 * Turns a saved layout into one that holds every panel exactly once. A name that is not a panel, or that comes twice, is dropped. A panel
 * that is not named goes to the dock it starts in.
 */
export function readLayout(saved: SavedLayout | null, absent: PanelID[] = []): Layout {
  if (!saved) return { ...firstLayout, absent };
  const placed = new Set<PanelID>();
  const docks = mapDocks(firstLayout.docks, (_, side) => {
    const names = saved.docks[side].panels;
    const panels = panelIDs.filter(panel => names.includes(panel) && !placed.has(panel)).sort((first, second) => names.indexOf(first) - names.indexOf(second));
    for (const panel of panels) placed.add(panel);
    return { is_open: saved.docks[side].is_open, panels, width: saved.docks[side].width };
  });
  return {
    docks: mapDocks(docks, (dock, side) => ({ ...dock, panels: [...dock.panels, ...firstLayout.docks[side].panels.filter(panel => !placed.has(panel))] })),
    folded: panelIDs.filter(panel => saved.folded.includes(panel)),
    hidden: panelIDs.filter(panel => saved.hidden.includes(panel)),
    projects: saved.projects,
    absent,
  };
}

/** What the helper keeps of a layout. */
export function savedPart({ docks, folded, hidden, projects }: Layout): SavedLayout {
  return { docks, folded, hidden, projects };
}

export function findDock(layout: Layout, panel: PanelID): DockSide {
  return dockSides.find(side => layout.docks[side].panels.includes(panel)) ?? "left";
}

/** The panels of a dock that can be seen, in order. */
export function shownPanels(layout: Layout, side: DockSide): PanelID[] {
  return layout.docks[side].panels.filter(panel => !layout.hidden.includes(panel) && !layout.absent.includes(panel));
}

/** The one column of a phone: the panels of each dock in turn. The chat list is left out, because a phone gives it a screen of its own. */
export function columnPanels(layout: Layout): PanelID[] {
  return dockSides.flatMap(side => shownPanels(layout, side)).filter(panel => panel !== "chats");
}

/** The left dock also holds the way to the Desk, so it can be open with no panels. */
export function isDockShown(layout: Layout, side: DockSide): boolean {
  return layout.docks[side].is_open && (side === "left" || shownPanels(layout, side).length > 0);
}

/** Moves a panel to a dock and opens the dock. The panel goes in front of `before`, or to the end when that is null. */
export function movePanel(layout: Layout, panel: PanelID, side: DockSide, before: PanelID | null): Layout {
  if (panel === before) return layout;
  const docks = mapDocks(layout.docks, (dock, dockSide) => {
    const others = dock.panels.filter(other => other !== panel);
    if (dockSide !== side) return { ...dock, panels: others };
    const index = before === null ? -1 : others.indexOf(before);
    return { ...dock, is_open: true, panels: index === -1 ? [...others, panel] : others.toSpliced(index, 0, panel) };
  });
  return { ...layout, docks };
}

/**
 * Moves a panel past its neighbour in a list of shown panels: the ones in its dock, or the column of a phone. In a column the neighbour
 * can be in another dock, and the panel then joins that dock.
 */
export function stepPanel(layout: Layout, panel: PanelID, list: PanelID[], step: 1 | -1): Layout {
  const neighbour = list[list.indexOf(panel) + step];
  if (!list.includes(panel) || !neighbour) return layout;
  const side = findDock(layout, neighbour);
  if (step === -1) return movePanel(layout, panel, side, neighbour);
  const others = layout.docks[side].panels.filter(other => other !== panel);
  return movePanel(layout, panel, side, others[others.indexOf(neighbour) + 1] ?? null);
}

/** The docks that can be made wider, with the least and the most they take and the width they start with. */
export const dockWidths = { left: { least: 220, most: 480, first: 280 }, right: { least: 280, most: 640, first: 328 } } as const;
export type WidthSide = keyof typeof dockWidths;

export function dockWidth(layout: Layout, side: WidthSide): number {
  return layout.docks[side].width ?? dockWidths[side].first;
}

/** Null puts back the width the dock starts with. */
export function setDockWidth(layout: Layout, side: WidthSide, width: number | null): Layout {
  const { least, most } = dockWidths[side];
  const kept = width === null ? null : Math.round(Math.min(most, Math.max(least, width)));
  return { ...layout, docks: mapDocks(layout.docks, (dock, dockSide) => (dockSide === side ? { ...dock, width: kept } : dock)) };
}

export function setFolded(layout: Layout, panel: PanelID, isFolded: boolean): Layout {
  const others = layout.folded.filter(other => other !== panel);
  return { ...layout, folded: isFolded ? [...others, panel] : others };
}

export function hidePanel(layout: Layout, panel: PanelID): Layout {
  return { ...layout, hidden: [...layout.hidden.filter(other => other !== panel), panel] };
}

/** Brings a hidden panel back where it was, and opens its dock. */
export function showPanel(layout: Layout, panel: PanelID): Layout {
  const side = findDock(layout, panel);
  return { ...setDockOpen(layout, side, true), hidden: layout.hidden.filter(other => other !== panel) };
}

/** Shows a panel with its content in view. A layout that shows it already is returned as it is. */
export function revealPanel(layout: Layout, panel: PanelID): Layout {
  const isRevealed = !layout.hidden.includes(panel) && !layout.folded.includes(panel) && isDockShown(layout, findDock(layout, panel));
  return isRevealed ? layout : setFolded(showPanel(layout, panel), panel, false);
}

export function setDockOpen(layout: Layout, side: DockSide, isOpen: boolean): Layout {
  return { ...layout, docks: { ...layout.docks, [side]: { ...layout.docks[side], is_open: isOpen } } };
}
