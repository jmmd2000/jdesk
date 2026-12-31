<script lang="ts">
  import { showUnseen } from "$lib/chats/approvals";
  import { chatTitle } from "$lib/chats/labels";
  import { laneStatus, subagentTitle, type Lane } from "$lib/chats/lanes";
  import AgentMark from "$lib/components/AgentMark.svelte";
  import Icon from "$lib/components/Icon.svelte";
  import { childModel } from "./childModel";
  import ChildEntries from "./ChildEntries.svelte";
  import LaneEntries from "./LaneEntries.svelte";
  import LaneTime from "./LaneTime.svelte";

  /** A lane that a link led to is open. `wantedCallID` is the call in it that the link is for. */
  let { lane, isWanted, wantedCallID }: { lane: Lane; isWanted: boolean; wantedCallID?: string } = $props();

  let isOpen = $derived(isWanted);
  const title = $derived(showUnseen(lane.type === "child" ? chatTitle(lane.chat) : subagentTitle(lane.subagent)));
  const detail = $derived(lane.type === "child" ? childModel(lane.chat) : lane.subagent.kind);
</script>

<button type="button" aria-expanded={isOpen} data-wanted={isWanted && wantedCallID === undefined ? "" : undefined} onclick={() => (isOpen = !isOpen)}>
  <span class="mark"
    >{#if lane.type === "child" && lane.chat.agent}<AgentMark agent={lane.chat.agent} />{:else}<Icon name="branch" />{/if}</span
  >
  <b>{title}</b>
  {#if detail}<span class={["detail", { isModel: lane.type === "child" }]}>{detail}</span>{/if}
  <LaneTime status={laneStatus(lane)} />
  <span class={["arrow", { isOpen }]}><Icon name="right" /></span>
</button>
{#if isOpen}
  <div>
    {#if lane.type === "child"}<ChildEntries chat={lane.chat} />{:else}<LaneEntries entries={lane.entries} {wantedCallID} />{/if}
  </div>
{/if}

<style>
  button {
    width: 100%;
    height: 34px;
    padding: 0 10px;
    border-radius: var(--radius-medium);
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 13px;
    text-align: left;

    &:hover {
      background: var(--background-subtle);
    }

    @media (width < 720px) {
      height: 44px;
      padding: 0 12px;
      font-size: 14px;
    }
  }

  .mark {
    flex: none;
    width: 16px;
    display: grid;
    place-items: center;
    color: var(--text-tertiary);
  }

  b,
  .detail {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  b {
    font-weight: 500;
  }

  /* The detail is cut before the title is. */
  .detail {
    flex: 0 100 auto;
    color: var(--text-tertiary);

    &.isModel {
      flex: none;
    }
  }

  .arrow {
    display: grid;
    color: var(--text-tertiary);
    transition: transform 160ms var(--ease);

    &.isOpen {
      transform: rotate(90deg);
    }
  }

  div {
    padding: 0 14px 14px 34px;

    @media (width < 720px) {
      padding: 0 12px 12px;
    }
  }
</style>
