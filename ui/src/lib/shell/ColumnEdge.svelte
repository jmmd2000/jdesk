<script lang="ts">
  import { innerWidth } from "svelte/reactivity/window";
  import { setColumnWidth, widthLimits, type Column, type Layout } from "./layout";
  import { panelLayout } from "./panelLayout.svelte";

  /** The edge of a column beside the chat. Dragging it makes the column wider or narrower, the arrow keys do the same, and a double click puts it back. */
  let { column }: { column: Column } = $props();

  const keyStep = 16;
  const names: Record<Column, string> = { left: "Width of the left dock", right: "Width of the right dock", artefact: "Width of the artefact" };

  const width = $derived(column === "left" ? panelLayout.widths.left : panelLayout.widths.side);
  const limits = $derived(widthLimits(column, innerWidth.current ?? 0, panelLayout.widths));
  /** A drag to the right widens the left dock and narrows a column on the right. */
  const direction = $derived(column === "left" ? 1 : -1);
  let start = $state<{ x: number; width: number } | null>(null);

  function withWidth(wanted: number): (layout: Layout) => Layout {
    const width = Math.round(Math.min(limits.most, Math.max(limits.least, wanted)));
    return layout => setColumnWidth(layout, column, width);
  }

  function handleDown(event: PointerEvent & { currentTarget: HTMLElement }): void {
    if (event.button !== 0) return;
    event.preventDefault();
    event.currentTarget.setPointerCapture(event.pointerId);
    start = { x: event.clientX, width };
    panelLayout.isResizing = true;
  }

  function handleMove(event: PointerEvent): void {
    if (start) panelLayout.preview(withWidth(start.width + (event.clientX - start.x) * direction));
  }

  function handleUp(): void {
    if (start && start.width !== width) panelLayout.change(layout => layout);
    start = null;
    panelLayout.isResizing = false;
  }

  function handleKey(event: KeyboardEvent): void {
    const step = { ArrowLeft: -keyStep, ArrowRight: keyStep }[event.key];
    if (step === undefined) return;
    event.preventDefault();
    panelLayout.change(withWidth(width + step * direction));
  }
</script>

<!-- A separator that can be moved is a control, which the rules below don't know. -->
<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
<div
  class={{ isOnRight: column === "left", isMoving: start }}
  role="separator"
  tabindex="0"
  aria-orientation="vertical"
  aria-label={names[column]}
  aria-valuenow={width}
  aria-valuemin={limits.least}
  aria-valuemax={limits.most}
  onpointerdown={handleDown}
  onpointermove={handleMove}
  onpointerup={handleUp}
  onpointercancel={handleUp}
  ondblclick={() => panelLayout.change(layout => setColumnWidth(layout, column, null))}
  onkeydown={handleKey}
></div>

<style>
  div {
    position: absolute;
    z-index: 3;
    inset-block: 0;
    left: -5px;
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

    &.isOnRight {
      left: auto;
      right: -5px;
    }
  }
</style>
