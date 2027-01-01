<script lang="ts">
  import { showUnseen } from "$lib/chats/approvals";
  import { laneStatus, type Lane } from "$lib/chats/lanes";
  import AgentMark from "$lib/components/AgentMark.svelte";
  import Icon from "$lib/components/Icon.svelte";
  import LaneDetail from "./LaneDetail.svelte";
  import LaneTime from "./LaneTime.svelte";
  import { describeLane } from "./describeLane";

  interface Props {
    lane: Lane;
    /** A link led to this lane, so it is open. */
    isWanted: boolean;
    /** The call in it that the link is for. */
    wantedCallID?: string;
  }

  let { lane, isWanted, wantedCallID }: Props = $props();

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
    <span class="line">{showUnseen(line)}</span>
  </span>
  <span class="time"><LaneTime {status} /></span>
  <span class={["arrow", { isOpen }]}><Icon name="right" /></span>
</button>
{#if isOpen}
  <div><LaneDetail {lane} {wantedCallID} /></div>
{/if}

<style>
  button {
    width: 100%;
    min-height: calc(52px * var(--text-scale) - var(--row-tightening));
    padding: 8px 12px;
    border-radius: var(--radius-medium);
    display: flex;
    align-items: center;
    gap: 10px;
    font-size: calc(14px * var(--text-scale));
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
    font-size: calc(12px * var(--text-scale));
    color: var(--text-tertiary);
  }

  .line {
    min-height: 1.5em;
    font-size: calc(13px * var(--text-scale));
    color: var(--text-secondary);
  }

  .time {
    flex: none;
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
