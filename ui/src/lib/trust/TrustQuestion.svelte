<script lang="ts">
  import { showUnseen } from "$lib/chats/approvals";
  import { agentNames, shortenPath } from "$lib/chats/labels";
  import AskFrame from "$lib/components/AskFrame.svelte";
  import Button from "$lib/components/Button.svelte";
  import type { FolderTrust } from "./folderTrust.svelte";

  let { trust }: { trust: FolderTrust } = $props();

  const kinds = { hook: "Hook", mcp_server: "MCP server" };
</script>

{#if trust.request}
  {@const { agent, inspection, answer } = trust.request}
  {@const title = `Trust ${shortenPath(inspection.folder)}?`}
  <div class="question">
    <AskFrame label={title}>
      {#snippet header()}<h3>{title}</h3>{/snippet}
      <p>{agentNames[agent]} runs these without asking.</p>
      <ul>
        {#each inspection.runs as run, index (index)}
          <li>
            <code>{showUnseen(run.runs)}</code>
            <small>{kinds[run.kind]} in {showUnseen(run.file)}</small>
          </li>
        {/each}
      </ul>
      {#snippet footer()}
        <Button onclick={() => answer(false)}>Cancel</Button>
        <Button variant="primary" onclick={() => answer(true)}>Trust</Button>
      {/snippet}
    </AskFrame>
  </div>
{/if}

<style>
  .question {
    margin-bottom: 12px;
  }

  p {
    font-size: 13px;
    color: var(--text-secondary);
  }

  ul {
    max-height: 40dvh;
    margin-top: 8px;
    border: 1px solid var(--border);
    border-radius: var(--radius-small);
    background: var(--background-subtle);
    overflow: hidden auto;
  }

  li {
    padding: 7px 10px;

    & + li {
      border-top: 1px solid var(--border);
    }
  }

  code {
    display: block;
    font: 500 13px/1.5 var(--mono);
    letter-spacing: 0;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }

  small {
    font-size: 12.5px;
    color: var(--text-tertiary);
    overflow-wrap: anywhere;
  }
</style>
