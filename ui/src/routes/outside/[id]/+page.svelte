<script lang="ts">
  import { page } from "$app/state";
  import { helper } from "$lib/helper.svelte";
  import SessionScreen from "$lib/outside/SessionScreen.svelte";
  import FeatureScreen from "$lib/shell/FeatureScreen.svelte";
  import ChatNotFound from "$lib/shell/ChatNotFound.svelte";

  const session = $derived(helper.rows.findOutsideSession(page.params.id ?? ""));
</script>

<FeatureScreen feature="outside" title="Chat">
  {#if session}
    {#key session.id}<SessionScreen {session} />{/key}
  {:else}
    <ChatNotFound />
  {/if}
</FeatureScreen>
