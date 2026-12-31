<script lang="ts">
  import PanelView from "./PanelView.svelte";
  import { shownPanels, type DockSide } from "./layout";
  import { panelDrag } from "./panelDrag.svelte";
  import { panelLayout } from "./panelLayout.svelte";

  /** The panels of one dock, with a line where a panel that is being moved would go. */
  let { side }: { side: DockSide } = $props();

  const place = $derived(panelDrag.place?.side === side ? panelDrag.place : null);
</script>

{#each shownPanels(panelLayout.current, side) as panel (panel)}
  {#if place?.before === panel}<div class="dropLine"></div>{/if}
  <PanelView {panel} />
{/each}
{#if place && place.before === null}<div class="dropLine"></div>{/if}

<style>
  .dropLine {
    flex: none;
    align-self: stretch;
    min-width: 2px;
    min-height: 2px;
    margin: -1px;
    border-radius: 1px;
    background: var(--accent);
    pointer-events: none;
  }
</style>
