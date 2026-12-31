<script lang="ts">
  import { showUnseen } from "$lib/chats/approvals";
  import { agentNames, shortenPath } from "$lib/chats/labels";
  import AskFrame from "$lib/components/AskFrame.svelte";
  import Button from "$lib/components/Button.svelte";
  import ReadBox from "$lib/components/ReadBox.svelte";
  import { AnswerGuard } from "$lib/requests/answerGuard.svelte";
  import type { TrustRequest } from "./folderTrust.svelte";

  /** A yes lets everything in the list run, so it counts only after a pause and once the end of the list was shown. */
  let { request }: { request: TrustRequest } = $props();

  const kinds = { hook: "Hook", mcp_server: "MCP server" };

  const guard = new AnswerGuard();
  let isRead = $state(false);

  const inspection = $derived(request.inspection);
  const title = $derived(`Trust ${shortenPath(inspection.folder)}?`);
  const canTrust = $derived(guard.isReady && isRead);

  function answer(event: MouseEvent, isTrusted: boolean): void {
    if (guard.allowsClick(event) && (canTrust || !isTrusted)) request.answer(isTrusted);
  }
</script>

<div class="question" {@attach guard.watch}>
  <AskFrame label={title}>
    {#snippet header()}<h3>{title}</h3>{/snippet}
    <p>{agentNames[request.agent]} runs these without asking.</p>
    <ReadBox content={inspection} bind:isRead>
      <ul>
        {#each inspection.runs as run, index (index)}
          <li>
            <code>{showUnseen(run.runs)}</code>
            <small>{kinds[run.kind]} in {showUnseen(run.file)}</small>
          </li>
        {/each}
      </ul>
    </ReadBox>
    {#snippet footer()}
      <Button aria-disabled={!guard.isReady} onclick={event => answer(event, false)}>Cancel</Button>
      <Button variant="primary" aria-disabled={!canTrust} onclick={event => answer(event, true)}>Trust</Button>
    {/snippet}
  </AskFrame>
</div>

<style>
  .question {
    margin-bottom: 12px;
  }

  p {
    margin-bottom: 8px;
    font-size: calc(13px * var(--text-scale));
    color: var(--text-secondary);
  }

  li + li {
    /* The line runs from one edge of the box to the other. */
    margin: 7px -10px 0;
    padding: 7px 10px 0;
    border-top: 1px solid var(--border);
  }

  code {
    display: block;
    font: inherit;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }

  small {
    font: calc(12.5px * var(--text-scale))/1.5 var(--sans);
    color: var(--text-tertiary);
    overflow-wrap: anywhere;
  }
</style>
