<script lang="ts">
  import type { Snippet } from "svelte";
  import Notice from "$lib/components/Notice.svelte";
  import type { Feature } from "$lib/data/features";
  import { helper } from "$lib/helper.svelte";
  import EmptyMain from "./EmptyMain.svelte";
  import TopBar from "./TopBar.svelte";

  /** A screen of a part that the helper may not have yet. Its links are hidden then, and its address still works. */
  let { feature, title, children }: { feature: Feature; title: string; children: Snippet } = $props();
</script>

{#if helper.offers(feature)}
  {@render children()}
{:else}
  <TopBar {title} />
  <EmptyMain>
    {#if helper.status === "ready"}<div><Notice title="Not available yet" /></div>{/if}
  </EmptyMain>
{/if}

<style>
  div {
    width: 100%;
    max-width: 640px;
    margin: auto;
    padding: 0 24px 140px;
  }
</style>
