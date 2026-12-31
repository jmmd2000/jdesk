<script lang="ts">
  import type { FolderTrust } from "./folderTrust.svelte";
  import TrustCard from "./TrustCard.svelte";

  let { trust }: { trust: FolderTrust } = $props();
</script>

{#if trust.request}
  {#key trust.request}<TrustCard request={trust.request} />{/key}
{/if}
