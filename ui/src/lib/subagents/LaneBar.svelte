<script lang="ts">
  import type { LaneSpan, LaneStatus } from "$lib/chats/lanes";
  import { clock } from "$lib/clock.svelte";

  /** When a lane worked, beside the others of its turn. */
  let { status, span }: { status: LaneStatus; span: LaneSpan } = $props();

  const length = $derived(Math.max(span.end - span.start, 1));
  const percent = (time: number) => ((time - span.start) / length) * 100;
  const start = $derived(percent(status.startedAt));
  const end = $derived(percent(status.endedAt ?? clock.now));
</script>

<span aria-hidden="true"><i class={status.tone} style:left="{start}%" style:width="{end - start}%"></i></span>

<style>
  span {
    flex: none;
    position: relative;
    display: block;
    height: 4px;
    border-radius: 2px;
    background: var(--fill);
  }

  i {
    position: absolute;
    inset-block: 0;
    min-width: 4px;
    border-radius: 2px;
    background: var(--text-tertiary);

    &.working {
      background: var(--accent);
    }

    &.waiting {
      background: var(--warning);
    }

    &.failed {
      background: var(--removed);
    }
  }
</style>
