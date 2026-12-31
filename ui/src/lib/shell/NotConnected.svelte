<script lang="ts">
  import Button from "$lib/components/Button.svelte";
  import Notice from "$lib/components/Notice.svelte";
  import type { ConnectionStatus } from "$lib/data/helperClient";
  import { startCommand } from "./startCommand";

  let { status }: { status: ConnectionStatus } = $props();
</script>

<div>
  {#if status === "outdated"}
    <Notice title="jdesk was updated">
      The page and the helper are not the same version. Reload the page. If this message stays, restart the helper.
      {#snippet footer()}<Button onclick={() => location.reload()}>Reload</Button>{/snippet}
    </Notice>
  {:else if status === "signedOut"}
    <Notice title="Not signed in">
      Run this in a WSL terminal, then open the address it prints.
      <code>jdesk open</code>
    </Notice>
  {:else}
    <Notice title="Can't reach the helper">
      Run this in a WSL terminal to start it.
      <code>{startCommand}</code>
    </Notice>
  {/if}
</div>

<style>
  div {
    width: 100%;
    max-width: 640px;
    margin: auto;
    padding: 0 24px 140px;

    @media (width < 720px) {
      padding: 0 16px 140px;
    }
  }

  code {
    display: block;
    margin-top: 8px;
    padding: 7px 10px;
    border: 1px solid var(--border);
    border-radius: var(--radius-small);
    background: var(--background-subtle);
    font: 500 calc(13px * var(--text-scale)) var(--mono);
    letter-spacing: 0;
    color: var(--text);
  }
</style>
