<script lang="ts" module>
  /** Where a menu was asked for, in the window. */
  export interface MenuPlace {
    x: number;
    y: number;
  }
</script>

<script lang="ts">
  import type { Attachment } from "svelte/attachments";
  import Menu, { type MenuItem } from "./Menu.svelte";

  /** The menu of a right click, at the pointer. A click outside it, a scroll or a change of the window closes it. */
  let { label, items, place, close }: { label: string; items: MenuItem[]; place: MenuPlace; close: () => void } = $props();

  let element: HTMLElement;
  /** Between the menu and the edge of the window. */
  const margin = 8;

  /** A menu that would go past the right edge starts further to the left. */
  const keepInWindow: Attachment<HTMLElement> = holder => {
    const width = holder.firstElementChild?.getBoundingClientRect().width ?? 0;
    holder.style.left = `${Math.max(margin, Math.min(place.x, innerWidth - width - margin))}px`;
  };

  function closeFromOutside(event: Event): void {
    if (!(event.target instanceof Node && element.contains(event.target))) close();
  }
</script>

<svelte:window onpointerdowncapture={closeFromOutside} onresize={close} onscrollcapture={closeFromOutside} onblur={close} />

<div bind:this={element} style:top="{place.y}px" {@attach keepInWindow}>
  <Menu {label} {items} side={place.y > innerHeight / 2 ? "above" : "below"} {close} />
</div>

<style>
  div {
    position: fixed;
    z-index: 5;
  }
</style>
