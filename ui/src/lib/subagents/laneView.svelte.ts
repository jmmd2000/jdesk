const storageKey = "lane_view";

export type LaneViewName = "list" | "map";

/** How the lanes of a turn are shown where there is room for a map. This browser keeps it. */
class LaneView {
  current = $state<LaneViewName>(localStorage.getItem(storageKey) === "list" ? "list" : "map");

  pick(view: LaneViewName): void {
    this.current = view;
    localStorage.setItem(storageKey, view);
  }
}

export const laneView = new LaneView();
