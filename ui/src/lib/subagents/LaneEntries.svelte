<script lang="ts">
  import MessageView from "$lib/chat/MessageView.svelte";
  import ToolRow from "$lib/chat/ToolRow.svelte";
  import type { LaneEntry } from "$lib/chats/lanes";

  /** `wantedCallID` is the call that a link led to. */
  let { entries, wantedCallID }: { entries: LaneEntry[]; wantedCallID?: string } = $props();
</script>

{#each entries as entry (entry.key)}
  {#if entry.type === "calls"}
    <ul>
      {#each entry.toolCalls as toolCall (toolCall.id)}
        <li class={{ isWanted: toolCall.id === wantedCallID }} data-wanted={toolCall.id === wantedCallID ? "" : undefined}><ToolRow {toolCall} /></li>
      {/each}
    </ul>
  {:else}
    <div><MessageView item={entry} /></div>
  {/if}
{:else}
  <p>Nothing yet</p>
{/each}

<style>
  ul,
  div {
    margin-top: 10px;
  }

  ul {
    border: 1px solid var(--border);
    border-radius: var(--radius-medium);
  }

  .isWanted {
    background: var(--fill);
  }

  p {
    margin-top: 10px;
    font-size: 13px;
    color: var(--text-tertiary);
  }
</style>
