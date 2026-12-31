<script lang="ts">
  import { helper } from "$lib/helper.svelte";
  import StatusLine from "$lib/components/StatusLine.svelte";
  import { startCommand } from "./startCommand";

  /** With no chats held there is nothing to look at meanwhile, and the main area says it instead. */
  const isShown = $derived(helper.status === "unreachable" && helper.rows.listChats().length > 0);
</script>

{#if isShown}
  <StatusLine title="Can't reach the helper.">Start it in a WSL terminal: <code>{startCommand}</code></StatusLine>
{/if}

<style>
  code {
    display: inline-block;
    font: 500 calc(12.5px * var(--text-scale)) var(--mono);
    letter-spacing: 0;
    overflow-wrap: anywhere;
  }
</style>
