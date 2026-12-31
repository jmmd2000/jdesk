<script lang="ts">
  import type { LaneStatus } from "$lib/chats/lanes";
  import { formatDuration } from "$lib/chats/times";
  import { clock } from "$lib/clock.svelte";

  let { status }: { status: LaneStatus } = $props();
</script>

<span class={status.tone}>{status.label} · {formatDuration((status.endedAt ?? clock.now) - status.startedAt)}</span>

<style>
  span {
    flex: none;
    margin-left: auto;
    font-size: 12px;
    font-variant-numeric: tabular-nums;
    color: var(--text-tertiary);

    @media (width < 720px) {
      font-size: 13px;
    }
  }

  .working {
    color: var(--accent);
  }

  .waiting {
    color: var(--warning);
  }

  .failed {
    color: var(--removed);
  }
</style>
