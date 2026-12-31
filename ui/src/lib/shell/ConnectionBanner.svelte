<script lang="ts">
  import { helper } from "$lib/helper.svelte";
  import { startCommand } from "./startCommand";

  /** With no chats held there is nothing to look at meanwhile, and the main area says it instead. */
  const isShown = $derived(helper.status === "unreachable" && helper.rows.listChats().length > 0);
</script>

{#if isShown}
  <div role="status"><b>Can't reach the helper.</b> Start it in PowerShell: <code>{startCommand}</code></div>
{/if}

<style>
  div {
    flex: none;
    min-height: 40px;
    padding: 8px 24px;
    border-bottom: 1px solid var(--border);
    background: var(--background-subtle);
    font-size: 13px;
    color: var(--text-secondary);

    @media (width < 720px) {
      padding: 8px 16px;
    }
  }

  b {
    font-weight: 500;
    color: var(--text);
  }

  code {
    display: inline-block;
    font: 500 12.5px var(--mono);
    letter-spacing: 0;
    overflow-wrap: anywhere;
  }
</style>
