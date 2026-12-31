<script lang="ts">
  import { tick } from "svelte";
  import Icon from "$lib/components/Icon.svelte";
  import Menu, { type MenuItem } from "$lib/components/Menu.svelte";
  import { screen } from "$lib/screen.svelte";
  import { columnPanels, findDock, hidePanel, movePanel, panelTitles, shownPanels, stepPanel, type DockSide, type PanelID } from "./layout";
  import { panelLayout } from "./panelLayout.svelte";

  /** The dotted handle: it can be dragged, and a click opens the same moves as a menu. */
  let { panel }: { panel: PanelID } = $props();

  let button: HTMLButtonElement;
  /** Where the menu is, from the button's place when it was clicked. The menu is outside the dock's own scrolling, which would cut it off. */
  let menuPlace = $state.raw<DOMRect | null>(null);

  const side = $derived(findDock(panelLayout.current, panel));
  const list = $derived(screen.isPhone ? columnPanels(panelLayout.current) : shownPanels(panelLayout.current, side));
  const isInRow = $derived(side === "bottom" && !screen.isPhone);

  const docks: { to: DockSide; label: string; icon: "leftDock" | "rightDock" | "bottomDock" }[] = [
    { to: "left", label: "Move to left dock", icon: "leftDock" },
    { to: "right", label: "Move to right dock", icon: "rightDock" },
    { to: "bottom", label: "Move to bottom dock", icon: "bottomDock" },
  ];

  const dockItems: MenuItem[] = $derived(
    docks
      .filter(({ to }) => to !== side)
      .map(({ to, label, icon }) => ({ type: "action", label, icon, isDisabled: false, run: () => void panelLayout.move(panel, layout => movePanel(layout, panel, to, null)) }))
  );

  const stepItems: MenuItem[] = $derived([
    { type: "action", label: isInRow ? "Move left" : "Move up", icon: isInRow ? "arrowLeft" : "up", isDisabled: list[0] === panel, run: () => void step(-1) },
    { type: "action", label: isInRow ? "Move right" : "Move down", icon: isInRow ? "arrowRight" : "arrowDown", isDisabled: list.at(-1) === panel, run: () => void step(1) },
  ]);

  const items: MenuItem[] = $derived([
    ...(screen.isPhone ? [] : [...dockItems, { type: "line" } as const]),
    ...(list.length > 1 ? [...stepItems, { type: "line" } as const] : []),
    { type: "action", label: "Hide", icon: "hide", isDisabled: false, run: () => void hide() },
  ]);

  function step(by: 1 | -1): Promise<void> {
    return panelLayout.move(panel, layout => stepPanel(layout, panel, list, by));
  }

  /** Focus goes to the control that brings the panel back. */
  async function hide(): Promise<void> {
    panelLayout.change(layout => hidePanel(layout, panel));
    await tick();
    document.querySelector<HTMLElement>(`[data-show="${panel}"], [data-panels] button`)?.focus();
  }

  function toggleMenu(): void {
    menuPlace = menuPlace ? null : button.getBoundingClientRect();
  }

  function close(): void {
    menuPlace = null;
    button.focus();
  }

  function closeFromOutside(event: PointerEvent): void {
    const isInside = event.target instanceof Node && button.parentElement?.contains(event.target);
    if (!isInside) menuPlace = null;
  }
</script>

<svelte:window onpointerdown={closeFromOutside} onresize={() => (menuPlace = null)} onscrollcapture={() => (menuPlace = null)} />

<div>
  <button type="button" data-grip aria-haspopup="menu" aria-expanded={menuPlace !== null} aria-label="Move {panelTitles[panel]}" bind:this={button} onclick={toggleMenu}>
    <Icon name="grip" size={14} />
  </button>
  {#if menuPlace}
    <div class="place" style:left="{menuPlace.left}px" style:top="{menuPlace.top}px" style:width="{menuPlace.width}px" style:height="{menuPlace.height}px">
      <Menu label="Move {panelTitles[panel]}" {items} side={menuPlace.top > innerHeight / 2 ? "above" : "below"} isAtEnd {close} />
    </div>
  {/if}
</div>

<style>
  button {
    flex: none;
    width: 24px;
    height: 24px;
    border-radius: var(--radius-tiny);
    display: grid;
    place-items: center;
    color: var(--text-tertiary);
    cursor: grab;
    /* A finger on the handle moves the panel and doesn't scroll the dock. */
    touch-action: none;
    transition:
      background-color 120ms var(--ease),
      color 120ms var(--ease);

    &:hover,
    &[aria-expanded="true"] {
      background: var(--fill);
      color: var(--text);
    }

    @media (width < 720px) {
      width: 44px;
      height: 44px;
      touch-action: auto;
    }
  }

  .place {
    position: fixed;
    z-index: 5;
  }
</style>
