<script lang="ts">
  import { formatDuration } from "$lib/chats/times";
  import { clock } from "$lib/clock.svelte";

  /** `startedAt` adds the time since then, for a turn that is still running. */
  let { label, startedAt, tone }: { label: string; startedAt?: number; tone?: "accent" | "warning" } = $props();
</script>

<p>
  {#if tone}<i class={tone}></i>{/if}{label}
  {#if startedAt !== undefined}<time>{formatDuration(clock.now - startedAt)}</time>{/if}
</p>

<style>
  p {
    height: 24px;
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 12px;
    font-weight: 500;
    color: var(--text-secondary);

    @media (width < 720px) {
      font-size: 13px;
    }
  }

  i {
    width: 6px;
    height: 6px;
    border-radius: 50%;

    &.accent {
      background: var(--agent-colour, var(--accent));
    }

    &.warning {
      background: var(--warning);
    }
  }

  time {
    font-weight: 400;
    font-variant-numeric: tabular-nums;
    color: var(--text-tertiary);
  }
</style>
