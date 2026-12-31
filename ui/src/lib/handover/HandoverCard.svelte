<script lang="ts">
  import { showUnseen } from "$lib/chats/approvals";
  import { agentNames, vendorNames } from "$lib/chats/labels";
  import { modelName } from "$lib/chats/models";
  import AskFrame from "$lib/components/AskFrame.svelte";
  import Button from "$lib/components/Button.svelte";
  import type { AgentChoice } from "$lib/messages/replies";
  import type { Handover } from "./handover.svelte";

  /** What the helper puts in place of a secret. */
  const hiddenMark = "[secret hidden]";

  let { handover, agents }: { handover: Handover; agents: AgentChoice[] } = $props();

  const picked = $derived(handover.picked);
  const preview = $derived(handover.preview);
  const parts = $derived(preview ? showUnseen(preview.text.replaceAll("\r\n", "\n")).split(hiddenMark) : []);
  const hiddenCount = $derived(preview?.hidden_count ?? 0);
</script>

{#if picked}
  {@const title = `Hand over to ${agentNames[picked.agent]}`}
  <div class="card">
    <AskFrame label={title}>
      {#snippet header()}<h3>{title}</h3>
        <span>{modelName(agents, picked)}</span>{/snippet}
      {#if preview}
        <p>
          This text goes to {vendorNames[picked.agent]} with your next message.
          {#if hiddenCount > 0}<b>{hiddenCount} {hiddenCount === 1 ? "secret" : "secrets"} hidden.</b>{/if}
        </p>
        <!-- The text scrolls, so the keyboard has to reach it. -->
        <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
        <pre tabindex="0" aria-label="Text to send">{#each parts as part, index (index)}{#if index > 0}<mark>secret hidden</mark>{/if}{part}{/each}</pre>
      {/if}
      {#if handover.problem}<p role="alert">{handover.problem}</p>{/if}
      {#snippet footer()}
        <Button onclick={() => handover.close()}>Cancel</Button>
        <Button variant="primary" disabled={!preview || handover.isSending} onclick={() => handover.confirm()}>Hand over</Button>
      {/snippet}
    </AskFrame>
  </div>
{/if}

<style>
  .card {
    margin-bottom: 12px;
  }

  span {
    color: var(--text-tertiary);
  }

  p {
    font-size: calc(13px * var(--text-scale));
    color: var(--text-secondary);

    & b {
      font-weight: 500;
      color: var(--text);
      white-space: nowrap;
    }

    &[role="alert"] {
      margin-top: 8px;
      font-weight: 500;
      color: var(--text);
    }
  }

  pre {
    max-height: 40dvh;
    margin-top: 8px;
    padding: 10px 12px;
    border: 1px solid var(--border);
    border-radius: var(--radius-small);
    background: var(--background-subtle);
    overflow: hidden auto;
    font: 400 calc(12.5px * var(--text-scale))/1.6 var(--mono);
    letter-spacing: 0;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }

  mark {
    padding: 1px 5px;
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-tiny);
    background: var(--fill);
    color: var(--text-secondary);
  }
</style>
