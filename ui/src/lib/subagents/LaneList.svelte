<script lang="ts">
  import { goto } from "$app/navigation";
  import { laneSpan, laneStatus, type Lane, type LaneTone } from "$lib/chats/lanes";
  import { clock } from "$lib/clock.svelte";
  import Button from "$lib/components/Button.svelte";
  import Segments from "$lib/components/Segments.svelte";
  import type { ChatRow, ChildChat, TurnRow } from "$lib/messages/rows";
  import { answersAddress } from "./addresses";
  import { childModel } from "./childModel";
  import LaneMap from "./LaneMap.svelte";
  import LaneRow from "./LaneRow.svelte";
  import { laneView } from "./laneView.svelte";

  interface Props {
    chat: ChatRow;
    turn: TurnRow | undefined;
    /** What the main agent wrote last in the turn. */
    reply: string;
    lanes: Lane[];
    /** The children that share a prompt. */
    comparisons: ChildChat[][];
    wantedLaneID?: string;
    wantedCallID?: string;
  }

  /** The subagents and child chats of one turn. */
  let { chat, turn, reply, lanes, comparisons, wantedLaneID, wantedCallID }: Props = $props();

  const span = $derived(lanes.length > 1 ? laneSpan(lanes, clock.now) : undefined);

  /** A map with fewer pixels than this has to be scrolled sideways, so the list is shown. */
  const smallestMap = 560;
  let width = $state(0);
  const hasMap = $derived(lanes.length > 1 && width >= smallestMap);

  const counted: LaneTone[] = ["working", "waiting", "failed"];
  const counts = $derived(
    counted.flatMap(tone => {
      const count = lanes.filter(lane => laneStatus(lane).tone === tone).length;
      return count === 0 ? [] : [`${count} ${tone}`];
    })
  );

  const names = new Intl.ListFormat("en-IE");
</script>

<section bind:clientWidth={width} aria-label="Subagents of this turn">
  {#if lanes.length > 1}
    <header>
      <b>{lanes.length} subagents</b>
      <span>{counts.join(", ")}</span>
      {#if hasMap}
        <Segments
          label="View"
          options={[
            { value: "list", name: "List" },
            { value: "map", name: "Map" },
          ]}
          value={laneView.current}
          onpick={view => laneView.pick(view)}
        />
      {/if}
    </header>
  {/if}
  {#if span && hasMap && laneView.current === "map"}
    <LaneMap {chat} {turn} {reply} {lanes} {span} {wantedLaneID} {wantedCallID} />
  {:else}
    <ul>
      {#each lanes as lane (lane.id)}
        <li><LaneRow {lane} {span} isWanted={lane.id === wantedLaneID} wantedCallID={lane.id === wantedLaneID ? wantedCallID : undefined} /></li>
      {/each}
    </ul>
  {/if}
  {#each comparisons as children (children[0].id)}
    <div class="comparison">
      <span>Same prompt: {names.format(children.map(childModel))}</span>
      <!-- eslint-disable-next-line svelte/no-navigation-without-resolve -- answersAddress resolves it -->
      <Button isSmall onclick={() => goto(answersAddress(chat.id, children[0].id))}>Compare</Button>
    </div>
  {/each}
</section>

<style>
  section {
    border: 1px solid var(--border);
    border-radius: var(--radius-medium);
    container-type: inline-size;
  }

  header {
    min-height: 44px;
    padding: 0 8px 0 14px;
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 13px;

    & b {
      font-weight: 600;
    }

    & span {
      flex: 1;
      color: var(--text-tertiary);
    }
  }

  li + li,
  .comparison {
    border-top: 1px solid var(--border);
  }

  .comparison {
    min-height: 34px;
    padding: 4px 8px 4px 14px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    font-size: 13px;
    color: var(--text-secondary);

    @media (width < 720px) {
      min-height: 44px;
      padding-left: 12px;
      font-size: 14px;
    }
  }

  span {
    min-width: 0;
    overflow-wrap: anywhere;
  }
</style>
