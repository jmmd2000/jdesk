import type { Attachment } from "svelte/attachments";
import { dragDistance, ignoreNextClick } from "./panelDrag.svelte";

/** Moves a section of the chat list with the mouse or a pen, by its header. A finger scrolls the list there, and has the menu. */
class GroupDrag {
  /** The key of the section that is being moved. */
  lifted = $state.raw<string | null>(null);
  /** The section that it would go in front of. Null for the end, and undefined while it isn't over the list. */
  before = $state.raw<string | null | undefined>(undefined);

  /** For the header of a section. `drop` gets the section that the moved one goes in front of. */
  handle(key: string, drop: (before: string | null) => void): Attachment<HTMLElement> {
    return header => {
      const press = (event: PointerEvent) => {
        if (event.button === 0 && event.pointerType !== "touch") this.follow(event, key, header, drop);
      };
      header.addEventListener("pointerdown", press);
      return () => header.removeEventListener("pointerdown", press);
    };
  }

  private follow(start: PointerEvent, key: string, header: HTMLElement, drop: (before: string | null) => void): void {
    const list = header.closest<HTMLElement>("[data-panel]");
    if (!list) return;
    const listening = new AbortController();
    const { signal } = listening;
    const stop = () => {
      listening.abort();
      this.lifted = null;
      this.before = undefined;
    };

    const move = (event: PointerEvent) => {
      if (event.pointerId !== start.pointerId) return;
      const isFar = Math.hypot(event.clientX - start.clientX, event.clientY - start.clientY) >= dragDistance;
      if (this.lifted === null && !isFar) return;
      this.lifted = key;
      this.before = findNext(list, event.clientX, event.clientY);
    };
    const end = (event: PointerEvent) => {
      if (event.pointerId !== start.pointerId) return;
      const { lifted, before } = this;
      stop();
      if (lifted === null) return;
      ignoreNextClick();
      if (before !== undefined && before !== key) drop(before);
    };
    const cancelWithKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") stop();
    };

    addEventListener("pointermove", move, { signal });
    addEventListener("pointerup", end, { signal });
    addEventListener("pointercancel", stop, { signal });
    addEventListener("keydown", cancelWithKey, { signal });
  }
}

/** The section whose upper half is under the pointer or below it. */
function findNext(list: HTMLElement, x: number, y: number): string | null | undefined {
  const box = list.getBoundingClientRect();
  if (x < box.left || x > box.right || y < box.top || y > box.bottom) return undefined;
  const next = [...list.querySelectorAll<HTMLElement>("[data-group]")].find(section => {
    const { top, height } = section.getBoundingClientRect();
    return y < top + height / 2;
  });
  return next?.dataset.group ?? null;
}

export const groupDrag = new GroupDrag();
