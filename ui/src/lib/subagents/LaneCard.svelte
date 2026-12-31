<script lang="ts">
  import { showUnseen } from "$lib/chats/approvals";
  import { laneStatus, type Lane } from "$lib/chats/lanes";
  import AgentMark from "$lib/components/AgentMark.svelte";
  import Icon from "$lib/components/Icon.svelte";
  import { describeLane } from "./describeLane";
  import LaneTime from "./LaneTime.svelte";

  let { lane }: { lane: Lane } = $props();

  const { title, model, line } = $derived(describeLane(lane));
  const status = $derived(laneStatus(lane));
</script>

<span class="top"
  >{#if lane.agent}<AgentMark agent={lane.agent} />{:else}<Icon name="branch" />{/if}<b>{showUnseen(title)}</b></span
>
<span class="line">{showUnseen(line)}</span>
<span class="foot"><span class="model">{model}</span><LaneTime {status} /></span>

<style>
  .top,
  .foot {
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 8px;
  }

  b,
  .line,
  .model {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  b {
    font-size: calc(14px * var(--text-scale));
    font-weight: 500;
  }

  .line {
    height: 20px;
    font-size: calc(13px * var(--text-scale));
    color: var(--text-secondary);
  }

  .model {
    font-size: calc(12px * var(--text-scale));
    color: var(--text-tertiary);
  }
</style>
