<script lang="ts">
  import Hills from "$lib/components/Hills.svelte";
  import { docks, type DockSide } from "./docks.svelte";

  let { side }: { side: Exclude<DockSide, "left"> } = $props();

  const names = { right: "Right dock", bottom: "Bottom dock" };
</script>

<aside class={side} aria-label={names[side]}>
  {#each docks[side].panels as Panel (Panel)}
    <Panel />
  {:else}
    <p>No panels</p>
  {/each}
  {#if side === "right"}<Hills left="(100vw - var(--right-dock-width))" />{/if}
</aside>

<style>
  aside {
    min-width: 0;
    min-height: 0;
    display: flex;
    background: var(--background-subtle);

    @media (width < 720px) {
      display: none;
    }
  }

  .right {
    width: var(--right-dock-width);
    flex-direction: column;
    border-left: 1px solid var(--border);
    padding-top: 8px;
    overflow: hidden auto;
  }

  .bottom {
    max-height: 264px;
    border-top: 1px solid var(--border);
  }

  p {
    height: 36px;
    padding: 0 20px;
    display: flex;
    align-items: center;
    font-size: 12px;
    color: var(--text-tertiary);
  }

  .bottom p {
    height: 48px;
    padding: 0 24px;
  }
</style>
