import type { Lane } from "./lanes";

/** Where the card of a lane is. The main agent has the first column to itself, so a lane's column is 1 or more. */
export interface LanePlace {
  lane: Lane;
  /** The lane that started this one. Null when the main agent did. */
  parentID: string | null;
  column: number;
  row: number;
}

/** A child chat is started by the main agent. So is a subagent whose own parent is not among the lanes before it. */
function findParent(lane: Lane, earlier: Lane[]): string | null {
  const parentID = lane.type === "subagent" ? lane.subagent.parent_subagent_id : null;
  return earlier.some(({ id }) => id === parentID) ? parentID : null;
}

/** Places each lane one column after the one that started it. The first lane that another started is on the row of that other. */
export function placeLanes(lanes: Lane[]): LanePlace[] {
  const parents = new Map(lanes.map((lane, index) => [lane.id, findParent(lane, lanes.slice(0, index))]));
  const places: LanePlace[] = [];
  let row = 0;
  const placeChildren = (parentID: string | null, column: number) => {
    for (const lane of lanes.filter(({ id }) => parents.get(id) === parentID)) {
      places.push({ lane, parentID, column, row });
      const placed = places.length;
      placeChildren(lane.id, column + 1);
      if (places.length === placed) row += 1;
    }
  };
  placeChildren(null, 1);
  return places;
}
