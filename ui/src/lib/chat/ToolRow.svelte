<script lang="ts">
  import type { ArtefactWrites } from "$lib/chats/artefactWrites";
  import { formatDuration, minutesBetween } from "$lib/chats/times";
  import { workOf } from "$lib/chats/workStrip";
  import { clock } from "$lib/clock.svelte";
  import Icon, { type IconName } from "$lib/components/Icon.svelte";
  import { helper } from "$lib/helper.svelte";
  import type { ToolCallRow } from "$lib/messages/rows";
  import ToolDetails from "./ToolDetails.svelte";

  let { toolCall, writes = new Map() }: { toolCall: ToolCallRow; writes?: ArtefactWrites } = $props();

  let isOpen = $state(false);
  const hasTimes = $derived(helper.rows.hasTimes(toolCall.turn_id));

  const work = $derived(workOf(toolCall, writes));
  const icons: Record<string, IconName> = { read: "file", edit: "pen", delete: "file", move: "file", search: "search" };
</script>

{#snippet summary()}
  <span class={["icon", work]}><Icon name={work === "artefact" ? "picture" : (icons[toolCall.kind] ?? "terminal")} /></span>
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
    <span class="end long"><i></i>Running {formatDuration(clock.now - toolCall.started_at)}</span>
  {/if}
{/snippet}

{#if toolCall.has_text}
  <button type="button" class="row" aria-expanded={isOpen} onclick={() => (isOpen = !isOpen)}>
    {@render summary()}
    <span class="arrow" class:isOpen><Icon name="right" size={14} /></span>
  </button>
  {#if isOpen}<ToolDetails {toolCall} />{/if}
{:else}
  <div class="row">{@render summary()}</div>
{/if}

<style>
  .row {
    width: 100%;
    min-width: 0;
    text-align: left;
    height: calc(34px * var(--text-scale) - var(--row-tightening));
    display: flex;
    align-items: center;
    gap: 10px;
    color: var(--text-secondary);

    @media (width < 720px) {
      height: 44px;
    }
  }

  .icon {
    flex: none;
    display: grid;
    color: var(--work-other);

    &.read {
      color: var(--work-read);
    }

    &.edit {
      color: var(--work-edit);
    }

    &.run {
      color: var(--work-run);
    }

    &.search {
      color: var(--work-search);
    }

    &.artefact {
      color: var(--work-artefact);
    }
  }

  .title {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-family: var(--mono);
    font-size: calc(12.5px * var(--text-scale));
    letter-spacing: 0;

    @media (width < 720px) {
      font-size: calc(13.5px * var(--text-scale));
    }
  }

  button.row {
    border-radius: var(--radius-small);

    &:hover {
      color: var(--text);
      background: var(--fill);
    }
  }

  .arrow {
    flex: none;
    display: grid;
    margin-left: auto;
    color: var(--text-tertiary);

    .end + & {
      margin-left: 0;
    }

    &.isOpen {
      transform: rotate(90deg);
    }
  }

  .end {
    flex: none;
    margin-left: auto;
    font-size: calc(12px * var(--text-scale));
    font-variant-numeric: tabular-nums;
    color: var(--text-tertiary);

    @media (width < 720px) {
      font-size: calc(13px * var(--text-scale));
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
