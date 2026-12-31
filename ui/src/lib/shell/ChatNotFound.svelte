<script lang="ts">
  import Notice from "$lib/components/Notice.svelte";
  import { helper } from "$lib/helper.svelte";
  import EmptyMain from "./EmptyMain.svelte";
  import TopBar from "./TopBar.svelte";
</script>

<TopBar title="Chat" />
<EmptyMain>
  {#if helper.status === "ready"}<div><Notice title="Chat not found" /></div>{/if}
</EmptyMain>

<style>
  div {
    width: 100%;
    max-width: 640px;
    margin: auto;
    padding: 0 24px 140px;
  }
</style>
