<script lang="ts">
  import Hills from "$lib/components/Hills.svelte";
  import DockPanels from "./DockPanels.svelte";
  import { shownPanels, type DockSide } from "./layout";
  import { panelDrag } from "./panelDrag.svelte";
  import { panelLayout } from "./panelLayout.svelte";

  let { side }: { side: Exclude<DockSide, "left"> } = $props();

  const names = { right: "Right dock", bottom: "Bottom dock" };
  /** An empty dock is open only while a panel is being moved. */
  const isEmpty = $derived(shownPanels(panelLayout.current, side).length === 0);
</script>

<aside class={[side, { isTarget: panelDrag.lifted }]} aria-label={names[side]} data-dock={side}>
  <DockPanels {side} />
  {#if isEmpty}<p>{names[side]}</p>{/if}
  {#if side === "right"}<div class="hills"><Hills left="(100vw - var(--right-dock-width))" /></div>{/if}
</aside>

<style>
  aside {
    min-width: 0;
    min-height: 0;
    display: flex;
    background: var(--background-subtle);
    transition: background-color 160ms var(--ease);

    &.isTarget {
      background: color-mix(in oklch, var(--accent) 5%, var(--background-subtle));
    }
  }

  .right {
    width: var(--right-dock-width);
    flex-direction: column;
    border-left: 1px solid var(--border);
    padding-top: 8px;
    overflow: hidden auto;

    & > :global(section:first-child) {
      border-top: 0;
    }
  }

  .hills {
    flex: 1 1 0;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }

  .bottom {
    max-height: 264px;
    border-top: 1px solid var(--border);

    & > :global(section) {
      flex: 1 1 0;
      min-height: 0;
      border-top: 0;
    }

    & > :global(section.isFolded) {
      flex: none;
    }

    & > :global(section ~ section) {
      border-left: 1px solid var(--border);
    }
  }

  /* There is no room for a third column, so the right dock lies under the main area too. */
  @media (width < 1100px) {
    .right {
      width: auto;
      max-height: 264px;
      flex-direction: row;
      padding-top: 0;
      border-left: 0;
      border-top: 1px solid var(--border);

      & > :global(section) {
        flex: 1 1 0;
        min-height: 0;
        border-top: 0;
      }

      & > :global(section.isFolded) {
        flex: none;
      }

      & > :global(section ~ section) {
        border-left: 1px solid var(--border);
      }
    }

    .hills {
      display: none;
    }
  }

  p {
    min-height: 48px;
    margin: auto;
    display: flex;
    align-items: center;
    font-size: 12px;
    color: var(--text-tertiary);
  }

  .right p {
    margin: 0 auto;
  }
</style>
