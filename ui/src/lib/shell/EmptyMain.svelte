<script lang="ts">
  import type { Snippet } from "svelte";
  import Hills from "$lib/components/Hills.svelte";
  import { panelLayout } from "./panelLayout.svelte";

  /** The main area when no chat fills it: its content, with the hills behind. */
  let { children }: { children?: Snippet } = $props();
</script>

<div class="empty">
  <div class="hills"><Hills left={panelLayout.current.docks.left.is_open ? "var(--left-dock-width)" : "0px"} /></div>
  <div class="content">{@render children?.()}</div>
</div>

<style>
  .empty {
    position: relative;
    flex: 1;
    min-height: 0;
    display: grid;
  }

  .hills {
    position: absolute;
    inset: auto 0 0;
    height: min(396px, 100%);
    display: flex;
    flex-direction: column;
  }

  .content {
    position: relative;
    min-width: 0;
    min-height: 0;
    display: flex;
    flex-direction: column;
    overflow: hidden auto;
  }
</style>
