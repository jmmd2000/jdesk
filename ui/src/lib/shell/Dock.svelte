<script lang="ts">
  import DockPanels from "./DockPanels.svelte";
  import { shownPanels, type DockSide } from "./layout";
  import { panelDrag } from "./panelDrag.svelte";
  import { panelLayout } from "./panelLayout.svelte";

  let { side }: { side: Exclude<DockSide, "left"> } = $props();

  const names = { right: "Right dock", bottom: "Bottom dock" };
  /** An empty dock is open only while a panel is being moved. */
  const isEmpty = $derived(shownPanels(panelLayout.current, side).length === 0);
</script>

<aside class={[side, { isTarget: panelDrag.lifted, isWide: panelLayout.wideDock === side }]} aria-label={names[side]} data-dock={side}>
  <DockPanels {side} />
  {#if isEmpty}<p>{names[side]}</p>{/if}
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
    overflow: hidden auto;

    & > :global(section:first-child) {
      padding-top: 0;
    }

    /* As high as the top bar, so their lines meet. */
    & > :global(section:first-child > header) {
      height: 51px;
    }
  }

  .bottom {
    max-height: 264px;
    border-top: 1px solid var(--border);

    & > :global(section) {
      flex: 1 1 0;
      min-height: 0;
      padding-top: 4px;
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

      & > :global(section),
      & > :global(section:first-child) {
        flex: 1 1 0;
        min-height: 0;
        padding-top: 4px;
      }

      & > :global(section:first-child > header) {
        height: 36px;
      }

      & > :global(section.isFolded:nth-child(n)) {
        flex: none;
      }

      & > :global(section ~ section) {
        border-left: 1px solid var(--border);
      }
    }
  }

  /* An open artefact takes the whole width of a dock under the main area, and the other panels go above or below it. */
  .bottom.isWide {
    height: 60dvh;
    max-height: none;
    flex-direction: column;
    overflow: hidden auto;

    & > :global(section) {
      flex: none;
      border-left: 0;
    }

    & > :global(section ~ section) {
      border-left: 0;
    }

    & > :global(section.isWide) {
      flex: 1 0 0;
      min-height: 320px;
    }
  }

  @media (width < 1100px) {
    .right.isWide {
      height: 60dvh;
      max-height: none;
      flex-direction: column;
      overflow: hidden auto;

      & > :global(section) {
        flex: none;
        border-left: 0;
      }

      & > :global(section ~ section) {
        border-left: 0;
      }

      & > :global(section.isWide) {
        flex: 1 0 0;
        min-height: 320px;
      }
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
