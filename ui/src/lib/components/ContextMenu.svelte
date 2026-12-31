<script lang="ts" module>
  /** Where a menu was asked for, in the window. */
  export interface MenuPlace {
    x: number;
    y: number;
  }
</script>

<script lang="ts">
  import Menu, { type MenuItem } from "./Menu.svelte";

  /** The menu of a right click, at the pointer. A click outside it, a scroll or a change of the window closes it. */
  let { label, items, place, close }: { label: string; items: MenuItem[]; place: MenuPlace; close: () => void } = $props();

  let element: HTMLElement;

  function closeFromOutside(event: Event): void {
    if (!(event.target instanceof Node && element.contains(event.target))) close();
  }
</script>

<svelte:window onpointerdowncapture={closeFromOutside} onresize={close} onscrollcapture={closeFromOutside} onblur={close} />

<div bind:this={element} style:left="{place.x}px" style:top="{place.y}px">
  <Menu {label} {items} side={place.y > innerHeight / 2 ? "above" : "below"} {close} />
</div>

<style>
  div {
    position: fixed;
    z-index: 5;
  }
</style>
