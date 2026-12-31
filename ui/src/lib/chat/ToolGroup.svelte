<script lang="ts">
  import { summariseToolCalls } from "$lib/chats/toolSummary";
  import Icon from "$lib/components/Icon.svelte";
  import type { ToolCallRow } from "$lib/messages/rows";
  import ToolRow from "./ToolRow.svelte";

  /** `wantedCallID` is the call that a link led to. The group is open then, and the call stands out. */
  let { toolCalls, wantedCallID }: { toolCalls: ToolCallRow[]; wantedCallID?: string } = $props();

  let isOpen = $derived(wantedCallID !== undefined);

  const phrases = $derived(summariseToolCalls(toolCalls));
</script>

<div class={{ isWanted: wantedCallID !== undefined }}>
  <button type="button" aria-expanded={isOpen} onclick={() => (isOpen = !isOpen)}>
    <span class={["arrow", { isOpen }]}><Icon name="right" size={14} /></span>
    <span class="summary">{phrases.join(", ")}</span>
  </button>
  {#if isOpen && toolCalls.length > 0}
    <ul>
      {#each toolCalls as toolCall (toolCall.id)}<li class={{ isWanted: toolCall.id === wantedCallID }}><ToolRow {toolCall} /></li>{/each}
    </ul>
  {/if}
</div>

<style>
  button {
    max-width: 100%;
    min-height: 26px;
    margin-left: -2px;
    padding-right: 6px;
    border-radius: var(--radius-tiny);
    display: flex;
    align-items: center;
    gap: 4px;
    font-size: 13px;
    font-weight: 500;
    color: var(--text-tertiary);
    text-align: left;

    &:hover {
      color: var(--text);
    }

    @media (width < 720px) {
      min-height: 44px;
      font-size: 14px;
    }
  }

  .summary {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .arrow {
    flex: none;
    display: grid;
    transition: transform 160ms var(--ease);

    &.isOpen {
      transform: rotate(90deg);
    }
  }

  ul {
    margin-top: 4px;
    padding: 4px 0;
    border: 1px solid var(--border);
    border-radius: var(--radius-medium);
  }

  li.isWanted {
    background: var(--fill);
  }
</style>
