<script lang="ts">
  import Button from "$lib/components/Button.svelte";
  import Notice from "$lib/components/Notice.svelte";

  /** Stands over the message box while a message can't go out, because two programs in one session lose each other's turns. */
  let { isBusy, retry, copy }: { isBusy: boolean; retry: () => void; copy: () => void } = $props();
</script>

<div>
  <Notice title="Open in another program">
    {#snippet footer()}
      <Button disabled={isBusy} onclick={copy}>Continue in a copy</Button>
      <Button variant="primary" disabled={isBusy} onclick={retry}>Try again</Button>
    {/snippet}
  </Notice>
</div>

<style>
  div {
    margin-bottom: 8px;
  }
</style>
