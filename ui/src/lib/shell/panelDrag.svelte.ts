import type { Attachment } from "svelte/attachments";
import { screen } from "$lib/screen.svelte";
import { dockSides, movePanel, type DockSide, type PanelID } from "./layout";
import { panelLayout } from "./panelLayout.svelte";

/** A press that moves less than this is a click. */
const dragDistance = 4;

/** A panel on its way to another place, with a picture of it that follows the pointer. */
interface LiftedPanel {
  panel: PanelID;
  picture: HTMLElement;
  width: number;
  left: number;
  top: number;
}

/** Where the panel would go. `before` is null for the end of the dock. */
interface DropPlace {
  side: DockSide;
  before: PanelID | null;
}

/** The place under a point, or null when no dock is there. */
function findPlace(panel: PanelID, x: number, y: number): DropPlace | null {
  const dock = document.elementFromPoint(x, y)?.closest<HTMLElement>("[data-dock]");
  const side = dockSides.find(candidate => candidate === dock?.dataset.dock);
  if (!dock || !side) return null;
  const isRow = getComputedStyle(dock).flexDirection === "row";
  const others = [...dock.querySelectorAll<HTMLElement>("[data-panel]")].filter(section => section.dataset.panel !== panel);
  const next = others.find(section => {
    const box = section.getBoundingClientRect();
    return isRow ? x < box.left + box.width / 2 : y < box.top + box.height / 2;
  });
  return { side, before: (next?.dataset.panel as PanelID | undefined) ?? null };
}

/** A copy of a panel to look at. A page in a frame would be loaded again, so it is left out. */
function pictureOf(section: HTMLElement): HTMLElement {
  const picture = section.cloneNode(true) as HTMLElement;
  for (const frame of picture.querySelectorAll("iframe")) frame.remove();
  return picture;
}

/** The browser sends a click when a drag ends on the button it started on. That click would open the handle's menu. */
function ignoreNextClick(): void {
  const listening = new AbortController();
  addEventListener("click", event => event.stopPropagation(), { capture: true, signal: listening.signal });
  setTimeout(() => listening.abort());
}

/** Moves a panel with the pointer. A mouse can take the panel by its whole header. A finger takes the handle, so the rest still scrolls. */
class PanelDrag {
  lifted = $state.raw<LiftedPanel | null>(null);
  place = $state.raw<DropPlace | null>(null);

  /** For a panel's header. */
  handle(panel: PanelID): Attachment<HTMLElement> {
    return header => {
      const press = (event: PointerEvent) => this.press(event, panel, header);
      header.addEventListener("pointerdown", press);
      return () => header.removeEventListener("pointerdown", press);
    };
  }

  private press(event: PointerEvent, panel: PanelID, header: HTMLElement): void {
    if (event.button !== 0 || screen.isPhone || !(event.target instanceof Element)) return;
    const isOnGrip = event.target.closest("[data-grip]") !== null;
    const isOnControl = event.target.closest("button, a, [role=menu]") !== null;
    if (!isOnGrip && (isOnControl || event.pointerType !== "mouse")) return;
    const section = header.closest<HTMLElement>("[data-panel]");
    if (section) this.follow(event, panel, section);
  }

  private follow(start: PointerEvent, panel: PanelID, section: HTMLElement): void {
    const box = section.getBoundingClientRect();
    const listening = new AbortController();
    const { signal } = listening;
    const stop = () => {
      listening.abort();
      this.lifted = null;
      this.place = null;
    };

    const move = (event: PointerEvent) => {
      if (event.pointerId !== start.pointerId) return;
      const isFar = Math.hypot(event.clientX - start.clientX, event.clientY - start.clientY) >= dragDistance;
      if (!this.lifted && !isFar) return;
      const picture = this.lifted?.picture ?? pictureOf(section);
      this.lifted = { panel, picture, width: box.width, left: box.left + event.clientX - start.clientX, top: box.top + event.clientY - start.clientY };
      this.place = findPlace(panel, event.clientX, event.clientY);
    };
    const drop = (event: PointerEvent) => {
      if (event.pointerId !== start.pointerId) return;
      const { lifted, place } = this;
      stop();
      if (!lifted) return;
      ignoreNextClick();
      if (place) void panelLayout.move(panel, layout => movePanel(layout, panel, place.side, place.before));
    };
    const cancelWithKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") stop();
    };

    addEventListener("pointermove", move, { signal });
    addEventListener("pointerup", drop, { signal });
    addEventListener("pointercancel", stop, { signal });
    addEventListener("keydown", cancelWithKey, { signal });
  }
}

export const panelDrag = new PanelDrag();
