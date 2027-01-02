<script lang="ts">
  import type { Snippet } from "svelte";
  import Clouds from "$lib/dither/Clouds.svelte";
  import { clouds } from "$lib/preferences.svelte";

  /** The main area when no chat fills it: its content, with the clouds behind unless they are off. */
  let { children, scroller = $bindable() }: { children?: Snippet; scroller?: HTMLDivElement } = $props();
</script>

<div class="empty">
  {#if clouds.current === "on"}<div class="clouds"><Clouds /></div>{/if}
  <div class="content" bind:this={scroller}>{@render children?.()}</div>
</div>

<style>
  .empty {
    position: relative;
    flex: 1;
    min-height: 0;
    display: grid;
  }

  .clouds {
    position: absolute;
    inset: auto 0 0;
    height: 56%;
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
