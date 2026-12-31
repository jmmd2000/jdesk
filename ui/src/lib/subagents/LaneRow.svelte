<script lang="ts">
  import { showUnseen } from "$lib/chats/approvals";
  import { laneStatus, type Lane, type LaneSpan } from "$lib/chats/lanes";
  import AgentMark from "$lib/components/AgentMark.svelte";
  import Icon from "$lib/components/Icon.svelte";
  import ChildEntries from "./ChildEntries.svelte";
  import LaneBar from "./LaneBar.svelte";
  import LaneBody from "./LaneBody.svelte";
  import LaneTime from "./LaneTime.svelte";
  import { describeLane } from "./describeLane";

  interface Props {
    lane: Lane;
    /** A link led to this lane, so it is open. */
    isWanted: boolean;
    /** The call in it that the link is for. */
    wantedCallID?: string;
    /** Of all lanes of the turn. Left out when there is only one. */
    span?: LaneSpan;
  }

  let { lane, isWanted, wantedCallID, span }: Props = $props();

  let isOpen = $derived(isWanted);
  const { title, model, line } = $derived(describeLane(lane));
  const status = $derived(laneStatus(lane));
</script>

<button type="button" aria-expanded={isOpen} data-wanted={isWanted && wantedCallID === undefined ? "" : undefined} onclick={() => (isOpen = !isOpen)}>
  <span class="mark"
    >{#if lane.agent}<AgentMark agent={lane.agent} />{:else}<Icon name="branch" />{/if}</span
  >
  <span class="words">
    <span class="top"
      ><b>{showUnseen(title)}</b>{#if model}<span class="model">{model}</span>{/if}</span
    >
    {#if line}<span class="line">{showUnseen(line)}</span>{/if}
  </span>
  {#if span}<LaneBar {status} {span} />{/if}
  <span class="time"><LaneTime {status} /></span>
  <span class={["arrow", { isOpen }]}><Icon name="right" /></span>
</button>
{#if isOpen}
  <div>
    {#if lane.type === "child"}
      <ChildEntries chat={lane.chat} />
    {:else}
      <LaneBody work={lane.work} note={[lane.subagent.kind, lane.subagent.effort && `${lane.subagent.effort} effort`].filter(Boolean).join(", ")} {wantedCallID} />
    {/if}
  </div>
{/if}

<style>
  button {
    width: 100%;
    min-height: 52px;
    padding: 8px 12px;
    border-radius: var(--radius-medium);
    display: flex;
    align-items: center;
    gap: 10px;
    font-size: 14px;
    text-align: left;

    &:hover {
      background: var(--background-subtle);
    }
  }

  .mark {
    flex: none;
    width: 16px;
    display: grid;
    place-items: center;
    color: var(--text-tertiary);
  }

  .words {
    flex: 1;
    min-width: 0;
    display: grid;
    gap: 2px;
  }

  .top {
    min-width: 0;
    display: flex;
    align-items: baseline;
    gap: 8px;
  }

  b,
  .model,
  .line {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  b {
    font-weight: 500;
  }

  .model {
    flex: none;
    font-size: 12px;
    color: var(--text-tertiary);
  }

  .line {
    font-size: 13px;
    color: var(--text-secondary);
  }

  /* As wide as the longest one, so the bars are under each other. */
  .time {
    flex: none;
    min-width: 96px;
    display: flex;

    @container (width < 560px) {
      min-width: 0;
    }
  }

  .arrow {
    flex: none;
    display: grid;
    color: var(--text-tertiary);
    transition: transform 160ms var(--ease);

    &.isOpen {
      transform: rotate(90deg);
    }
  }

  div {
    padding: 0 14px 16px 38px;

    @media (width < 720px) {
      padding: 0 12px 12px;
    }
  }
</style>
