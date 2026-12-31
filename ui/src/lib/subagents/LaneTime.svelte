<script lang="ts">
  import type { LaneStatus } from "$lib/chats/lanes";
  import { formatDuration } from "$lib/chats/times";
  import { clock } from "$lib/clock.svelte";

  let { status }: { status: LaneStatus } = $props();

  /** The history of a chat from outside jdesk has no times, and then a subagent starts and ends at the same one. */
  const isTimed = $derived(status.endedAt !== status.startedAt);
</script>

<span class={status.tone}
  >{status.label}{#if isTimed}&nbsp;· {formatDuration((status.endedAt ?? clock.now) - status.startedAt)}{/if}</span
>

<style>
  span {
    flex: none;
    margin-left: auto;
    font-size: calc(12px * var(--text-scale));
    font-variant-numeric: tabular-nums;
    color: var(--text-tertiary);

    @media (width < 720px) {
      font-size: calc(13px * var(--text-scale));
    }
  }

  .waiting {
    color: var(--warning);
  }

  .failed {
    color: var(--removed);
  }
</style>
