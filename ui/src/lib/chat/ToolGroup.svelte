<script lang="ts">
  import type { ArtefactWrites } from "$lib/chats/artefactWrites";
  import { formatDuration } from "$lib/chats/times";
  import { summariseToolCalls } from "$lib/chats/toolSummary";
  import { workBlocks, workTime } from "$lib/chats/workStrip";
  import { clock } from "$lib/clock.svelte";
  import Icon from "$lib/components/Icon.svelte";
  import { helper } from "$lib/helper.svelte";
  import type { ToolCallRow } from "$lib/messages/rows";
  import ToolRow from "./ToolRow.svelte";
  import WorkStrip from "./WorkStrip.svelte";

  /** `wantedCallID` is the call that a link led to. The group is open then, and the call stands out. */
  let { toolCalls, writes, wantedCallID }: { toolCalls: ToolCallRow[]; writes: ArtefactWrites; wantedCallID?: string } = $props();

  let isOpen = $derived(wantedCallID !== undefined);

  const phrases = $derived(summariseToolCalls(toolCalls, writes));
  const hasTimes = $derived(toolCalls.length > 0 && helper.rows.hasTimes(toolCalls[0].turn_id));
  const time = $derived(hasTimes ? workTime(toolCalls) : null);
  /** The clock is only read while a call runs, so that the rest is not drawn again each second. */
  const now = $derived(hasTimes ? (time === null ? clock.now : 0) : null);
</script>

<div class={{ isWanted: wantedCallID !== undefined }}>
  <button type="button" aria-expanded={isOpen} onclick={() => (isOpen = !isOpen)}>
    <WorkStrip blocks={workBlocks(toolCalls, now, writes)} />
    <span class="summary">{phrases.join(", ")}</span>
    {#if time !== null}<time>{formatDuration(time)}</time>{/if}
    <span class={["arrow", { isOpen }]}><Icon name="right" size={14} /></span>
  </button>
  {#if isOpen && toolCalls.length > 0}
    <ul>
      {#each toolCalls as toolCall (toolCall.id)}<li class={{ isWanted: toolCall.id === wantedCallID }}><ToolRow {toolCall} {writes} /></li>{/each}
    </ul>
  {/if}
</div>

<style>
  button {
    max-width: 100%;
    min-height: 28px;
    border-radius: var(--radius-tiny);
    display: flex;
    align-items: center;
    gap: 12px;
    font-size: calc(14px * var(--text-scale));
    font-weight: 500;
    color: var(--text-secondary);
    text-align: left;

    &:hover {
      color: var(--text);
    }

    @container (width < 460px) {
      flex-wrap: wrap;
      gap: 4px 10px;
    }

    @media (width < 720px) {
      min-height: 44px;
      padding-block: 8px;
      flex-wrap: wrap;
      gap: 6px 10px;
    }
  }

  .summary {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  time {
    font-size: calc(12px * var(--text-scale));
    font-weight: 400;
    font-variant-numeric: tabular-nums;
    color: var(--text-tertiary);
  }

  .arrow {
    flex: none;
    margin-left: -4px;
    display: grid;
    color: var(--text-tertiary);
    transition: transform 160ms var(--ease);

    &.isOpen {
      transform: rotate(90deg);
    }
  }

  ul {
    margin-top: 4px;
  }

  li.isWanted {
    border-radius: var(--radius-small);
    background: var(--fill);
    box-shadow: 0 0 0 4px var(--fill);
  }
</style>
