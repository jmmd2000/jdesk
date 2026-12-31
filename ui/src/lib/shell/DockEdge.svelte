<script lang="ts">
  import { dockWidth, dockWidths, setDockWidth, type WidthSide } from "./layout";
  import { panelLayout } from "./panelLayout.svelte";

  /** The edge of a side dock. Dragging it makes the dock wider or narrower, the arrow keys do the same, and a double click puts it back. */
  let { side }: { side: WidthSide } = $props();

  const keyStep = 16;
  const names = { left: "Width of the left dock", right: "Width of the right dock" };

  const width = $derived(dockWidth(panelLayout.current, side));
  /** A drag to the right widens the left dock and narrows the right one. */
  const direction = $derived(side === "left" ? 1 : -1);
  let start = $state<{ x: number; width: number } | null>(null);

  function handleDown(event: PointerEvent & { currentTarget: HTMLElement }): void {
    if (event.button !== 0) return;
    event.preventDefault();
    event.currentTarget.setPointerCapture(event.pointerId);
    start = { x: event.clientX, width };
  }

  function handleMove(event: PointerEvent): void {
    if (!start) return;
    const wanted = start.width + (event.clientX - start.x) * direction;
    panelLayout.preview(layout => setDockWidth(layout, side, wanted));
  }

  function handleUp(): void {
    if (start && start.width !== width) panelLayout.change(layout => layout);
    start = null;
  }

  function handleKey(event: KeyboardEvent): void {
    const step = { ArrowLeft: -keyStep, ArrowRight: keyStep }[event.key];
    if (step === undefined) return;
    event.preventDefault();
    panelLayout.change(layout => setDockWidth(layout, side, width + step * direction));
  }
</script>

<!-- A separator that can be moved is a control, which the rules below don't know. -->
<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
<div
  class={[side, { isMoving: start }]}
  role="separator"
  tabindex="0"
  aria-orientation="vertical"
  aria-label={names[side]}
  aria-valuenow={width}
  aria-valuemin={dockWidths[side].least}
  aria-valuemax={dockWidths[side].most}
  onpointerdown={handleDown}
  onpointermove={handleMove}
  onpointerup={handleUp}
  onpointercancel={handleUp}
  ondblclick={() => panelLayout.change(layout => setDockWidth(layout, side, null))}
  onkeydown={handleKey}
></div>

<style>
  div {
    position: absolute;
    z-index: 3;
    inset-block: 0;
    width: 9px;
    cursor: col-resize;
    touch-action: none;
    outline: none;

    /* The line that shows is thinner than what can be grabbed. */
    &::after {
      content: "";
      position: absolute;
      inset: 0 3px;
      background: var(--accent);
      opacity: 0;
      transition: opacity 120ms var(--ease);
    }

    &:hover::after,
    &:focus-visible::after,
    &.isMoving::after {
      opacity: 1;
    }
  }

  .left {
    right: -5px;
  }

  .right {
    left: -5px;
  }
</style>
