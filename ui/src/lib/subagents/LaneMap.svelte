<script lang="ts">
  import { placeLanes, type LanePlace } from "$lib/chats/laneMap";
  import { laneStatus, type Lane } from "$lib/chats/lanes";
  import type { ChatRow, TurnRow } from "$lib/messages/rows";
  import LaneCard from "./LaneCard.svelte";
  import LaneDetail from "./LaneDetail.svelte";
  import MainCard from "./MainCard.svelte";

  interface Props {
    chat: ChatRow;
    turn: TurnRow | undefined;
    /** What the main agent wrote last. */
    reply: string;
    lanes: Lane[];
    /** A link led to this lane, so it is open. */
    wantedLaneID?: string;
    wantedCallID?: string;
  }

  /** The lanes of a turn as cards, each joined to the one that started it. */
  let { chat, turn, reply, lanes, wantedLaneID, wantedCallID }: Props = $props();

  const cardHeight = 84;
  const rowHeight = 100;
  const smallestCard = 208;
  const largestCard = 280;

  let room = $state(0);
  let openID = $derived(wantedLaneID ?? null);

  const places = $derived(placeLanes(lanes));
  const columns = $derived(Math.max(...places.map(place => place.column)) + 1);
  const gap = $derived(columns > 2 ? 56 : 96);
  const cardWidth = $derived(Math.min(largestCard, Math.max(smallestCard, Math.floor((room - gap * (columns - 1)) / columns))));
  const height = $derived(Math.max(...places.map(place => place.row)) * rowHeight + cardHeight);
  const openLane = $derived(lanes.find(lane => lane.id === openID));

  const left = (column: number) => column * (cardWidth + gap);
  const middle = (row: number) => row * rowHeight + cardHeight / 2;

  /** From the right side of the card that started a lane to the left side of the lane's own. */
  function drawLine({ parentID, column, row }: LanePlace): string {
    const parentRow = places.find(place => place.lane.id === parentID)?.row ?? 0;
    const start = left(column) - gap;
    const turningPoint = start + gap / 2;
    return `M${start} ${middle(parentRow)}C${turningPoint} ${middle(parentRow)} ${turningPoint} ${middle(row)} ${left(column)} ${middle(row)}`;
  }
</script>

<div class="scroller">
  <div class="map" bind:clientWidth={room} style:height="{height}px" style:min-width="{left(columns) - gap}px">
    <svg aria-hidden="true">
      {#each places as place (place.lane.id)}<path class={laneStatus(place.lane).tone} style:--agent-colour={place.lane.agent ? `var(--agent-${place.lane.agent})` : null} d={drawLine(place)} />{/each}
    </svg>
    <div class="card main" style:width="{cardWidth}px" style:height="{cardHeight}px"><MainCard {chat} {turn} {reply} {lanes} /></div>
    {#each places as { lane, column, row } (lane.id)}
      <button
        type="button"
        class="card"
        aria-expanded={lane.id === openID}
        data-wanted={lane.id === wantedLaneID && wantedCallID === undefined ? "" : undefined}
        style:width="{cardWidth}px"
        style:height="{cardHeight}px"
        style:left="{left(column)}px"
        style:top="{row * rowHeight}px"
        onclick={() => (openID = lane.id === openID ? null : lane.id)}
      >
        <LaneCard {lane} />
      </button>
    {/each}
  </div>
</div>
{#if openLane}
  {#key openLane.id}
    <div class="detail"><LaneDetail lane={openLane} wantedCallID={openLane.id === wantedLaneID ? wantedCallID : undefined} /></div>
  {/key}
{/if}

<style>
  .scroller {
    padding: 8px 16px 16px;
    overflow: auto hidden;
  }

  .map {
    position: relative;
  }

  svg {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    pointer-events: none;
  }

  path {
    fill: none;
    stroke: color-mix(in oklch, var(--text-tertiary) 60%, var(--background));
    stroke-width: 1.5;

    &.working {
      stroke: var(--agent-colour, var(--accent));
    }

    &.waiting {
      stroke: var(--warning);
    }

    &.failed {
      stroke: var(--removed);
    }
  }

  .card {
    position: absolute;
    padding: 0 12px;
    border: 1px solid var(--border);
    border-radius: var(--radius-large);
    background: var(--background);
    display: grid;
    align-content: center;
    text-align: left;
    transition: border-color 120ms var(--ease);

    &.main {
      background: var(--background-subtle);
    }

    &:is(button):hover {
      border-color: var(--border-strong);
    }

    &[aria-expanded="true"] {
      border-color: var(--text);
    }
  }

  .detail {
    padding: 0 16px 16px;
    border-top: 1px solid var(--border);
  }
</style>
