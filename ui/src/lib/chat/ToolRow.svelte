<script lang="ts">
  import { formatDuration, minutesBetween } from "$lib/chats/times";
  import { clock } from "$lib/clock.svelte";
  import Icon, { type IconName } from "$lib/components/Icon.svelte";
  import { helper } from "$lib/helper.svelte";
  import type { ToolCallRow } from "$lib/messages/rows";

  let { toolCall }: { toolCall: ToolCallRow } = $props();

  const hasTimes = $derived(helper.rows.hasTimes(toolCall.turn_id));

  const icons: Record<string, IconName> = { read: "file", edit: "pen", delete: "file", move: "file", search: "search" };
</script>

<div>
  <Icon name={icons[toolCall.kind] ?? "terminal"} />
  <span class="title">{toolCall.title}</span>
  {#if toolCall.status === "failed"}
    <span class="end">Failed</span>
  {:else if !hasTimes}
    <!-- Nothing tells how long it took. -->
  {:else if toolCall.ended_at !== null}
    <span class="end">{formatDuration(toolCall.ended_at - toolCall.started_at)}</span>
  {:else if toolCall.long_running}
    <span class="end long"><i></i>Running for {minutesBetween(toolCall.started_at, clock.minute)} min</span>
  {:else}
    <span class="end">{formatDuration(clock.now - toolCall.started_at)}</span>
  {/if}
</div>

<style>
  div {
    height: 34px;
    padding: 0 10px;
    display: flex;
    align-items: center;
    gap: 8px;

    & > :global(svg) {
      color: var(--text-tertiary);
    }

    @media (width < 720px) {
      height: 44px;
      padding: 0 12px;
    }
  }

  .title {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-family: var(--mono);
    font-size: 12.5px;
    letter-spacing: 0;

    @media (width < 720px) {
      font-size: 13.5px;
    }
  }

  .end {
    flex: none;
    margin-left: auto;
    font-size: 12px;
    font-variant-numeric: tabular-nums;
    color: var(--text-tertiary);

    @media (width < 720px) {
      font-size: 13px;
    }
  }

  .long {
    display: flex;
    align-items: center;
    gap: 6px;
    color: var(--text-secondary);
  }

  i {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--warning);
  }
</style>
