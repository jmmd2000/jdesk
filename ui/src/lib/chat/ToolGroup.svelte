<script lang="ts">
  import { summariseToolCalls } from "$lib/chats/toolSummary";
  import Icon from "$lib/components/Icon.svelte";
  import type { ToolCallRow } from "$lib/messages/rows";
  import ToolRow from "./ToolRow.svelte";

  /** `wantedCallID` is the call that a link led to. The group is open then, and the call stands out. */
  let { toolCalls, subagentCount, wantedCallID }: { toolCalls: ToolCallRow[]; subagentCount: number; wantedCallID?: string } = $props();

  let isOpen = $derived(wantedCallID !== undefined);

  const phrases = $derived(summariseToolCalls(toolCalls, subagentCount));
</script>

<div class={{ isWanted: wantedCallID !== undefined }}>
  <button type="button" aria-expanded={isOpen} onclick={() => (isOpen = !isOpen)}>
    <Icon name="terminal" />
    <span class="summary"
      ><b>{phrases[0]}</b>{phrases
        .slice(1)
        .map(phrase => `, ${phrase}`)
        .join("")}</span
    >
    <span class={["arrow", { isOpen }]}><Icon name="right" /></span>
  </button>
  {#if isOpen && toolCalls.length > 0}
    <ul>
      {#each toolCalls as toolCall (toolCall.id)}<li class={{ isWanted: toolCall.id === wantedCallID }}><ToolRow {toolCall} /></li>{/each}
    </ul>
  {/if}
</div>

<style>
  div {
    border: 1px solid var(--border);
    border-radius: var(--radius-medium);
    transition: border-color 120ms var(--ease);

    &:has(button:hover) {
      border-color: var(--border-strong);
    }
  }

  button {
    width: 100%;
    height: 32px;
    padding: 0 10px;
    border-radius: var(--radius-medium);
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 13px;
    color: var(--text-secondary);
    text-align: left;

    & :global(svg) {
      color: var(--text-tertiary);
    }

    @media (width < 720px) {
      height: 42px;
      padding: 0 12px;
      font-size: 14px;
    }
  }

  .summary {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  b {
    font-weight: 500;
    color: var(--text);
  }

  .arrow {
    margin-left: auto;
    display: grid;
    transition: transform 160ms var(--ease);

    &.isOpen {
      transform: rotate(90deg);
    }
  }

  ul {
    padding: 4px 0;
    border-top: 1px solid var(--border);
  }

  div.isWanted {
    border-color: var(--border-strong);
  }

  li.isWanted {
    background: var(--fill);
  }
</style>
