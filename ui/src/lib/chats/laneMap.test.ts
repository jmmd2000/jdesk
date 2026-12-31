import fc from "fast-check";
import { expect, test } from "vitest";
import { placeLanes } from "./laneMap";
import type { Lane } from "./lanes";

/** A subagent's lane with only what the map reads. */
function lane(id: string, parentID: string | null = null): Lane {
  return { type: "subagent", id, subagent: { parent_subagent_id: parentID } } as Lane;
}

const outline = (lanes: Lane[]) => placeLanes(lanes).map(({ lane: { id }, column, row }) => `${id} ${column},${row}`);

test("a lane is beside the one that started it, and the next lane is under all of its own", () => {
  expect(outline([lane("a"), lane("b"), lane("b1", "b"), lane("b2", "b"), lane("c")])).toEqual(["a 1,0", "b 1,1", "b1 2,1", "b2 2,2", "c 1,3"]);
});

test("a lane whose parent is not there, or comes later, belongs to the main agent", () => {
  expect(outline([lane("a", "gone"), lane("b", "c"), lane("c"), lane("d", "d")])).toEqual(["a 1,0", "b 1,1", "c 1,2", "d 1,3"]);
});

test("every lane has one place, and no two share it", () => {
  const anyLanes = fc.array(fc.option(fc.nat(12)), { maxLength: 12 }).map(parents => parents.map((parent, index) => lane(String(index), parent === null ? null : String(parent))));
  fc.assert(
    fc.property(anyLanes, lanes => {
      const places = placeLanes(lanes);
      expect(places.map(place => place.lane.id).sort()).toEqual(lanes.map(({ id }) => id).sort());
      expect(new Set(places.map(({ column, row }) => `${column},${row}`)).size).toBe(lanes.length);
    })
  );
});
