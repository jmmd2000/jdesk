<script lang="ts">
  import { agentNames } from "$lib/chats/labels";
  import { formatClockTime, formatWhen, isToday } from "$lib/chats/times";
  import { clock } from "$lib/clock.svelte";
  import AgentMark from "$lib/components/AgentMark.svelte";
  import type { SegmentStart } from "$lib/chats/thread";
  import type { Agent } from "$lib/messages/rows";

  /** `before` is the agent that handed over. The line goes from its colour to that of the agent after it. */
  let { agent, before, start, startedAt }: { agent: Agent; before: Agent | null; start: SegmentStart; startedAt: number } = $props();

  const labels = $derived<Record<SegmentStart, string>>({
    new: agentNames[agent],
    outside: `${agentNames[agent]}, outside jdesk`,
    copied: "Continued in a copy",
    handed_over: `Continued in ${agentNames[agent]}`,
  });
  const minute = $derived(clock.minute);
  const time = $derived(isToday(startedAt, minute) ? formatClockTime(startedAt) : `${formatWhen(startedAt, minute)} ${formatClockTime(startedAt)}`);
</script>

<div class={{ isHandover: before }} style:--before={before ? `var(--agent-${before})` : null} style:--agent-colour="var(--agent-{agent})">
  <span><AgentMark {agent} />{labels[start]} · {time}</span>
</div>

<style>
  div {
    display: grid;
    grid-template-columns: 1fr auto 1fr;
    gap: 12px;
    align-items: center;
    font-size: calc(12px * var(--text-scale));
    font-weight: 500;
    color: var(--text-tertiary);

    &::before,
    &::after {
      content: "";
      height: 1px;
      background: var(--border);
    }

    &.isHandover::before {
      background: linear-gradient(to right, transparent, var(--before));
    }

    &.isHandover::after {
      background: linear-gradient(to right, var(--agent-colour), transparent);
    }

    @media (width < 720px) {
      font-size: calc(13px * var(--text-scale));
    }
  }

  span {
    display: flex;
    align-items: center;
    gap: 6px;
  }
</style>
