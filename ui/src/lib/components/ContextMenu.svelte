<script lang="ts" module>
  /** Where a menu was asked for, in the window, and on what. */
  export interface MenuPlace {
    x: number;
    y: number;
    owner: Element;
  }
</script>

<script lang="ts">
  import type { Attachment } from "svelte/attachments";
  import Menu, { type MenuItem } from "./Menu.svelte";

  /** The menu of a right click, at the pointer. A click outside it, a change of the window or a scroll of what it belongs to closes it. */
  let { label, items, place, close }: { label: string; items: MenuItem[]; place: MenuPlace; close: () => void } = $props();

  let element: HTMLElement;
  /** Between the menu and the edge of the window. */
  const margin = 8;

  /** A menu that would go past the right edge starts further to the left. */
  const keepInWindow: Attachment<HTMLElement> = holder => {
    const width = holder.firstElementChild?.getBoundingClientRect().width ?? 0;
    holder.style.left = `${Math.max(margin, Math.min(place.x, innerWidth - width - margin))}px`;
  };

  // A menu belongs to one place for as long as it exists.
  // svelte-ignore state_referenced_locally
  const ownerTop = place.owner.getBoundingClientRect().top;

  /** Another part of the page may scroll while the menu is open, such as a chat that grows. */
  function closeWhenMoved(): void {
    if (Math.abs(place.owner.getBoundingClientRect().top - ownerTop) > 1) close();
  }

  function closeFromOutside(event: Event): void {
    if (!(event.target instanceof Node && element.contains(event.target))) close();
  }
</script>

<svelte:window onpointerdowncapture={closeFromOutside} onresize={close} onscrollcapture={closeWhenMoved} onblur={close} />

<div bind:this={element} style:top="{place.y}px" {@attach keepInWindow}>
  <Menu {label} {items} side={place.y > innerHeight / 2 ? "above" : "below"} {close} />
</div>

<style>
  div {
    position: fixed;
    z-index: 5;
  }
</style>
