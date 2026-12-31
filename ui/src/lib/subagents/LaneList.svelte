<script lang="ts">
  import { goto } from "$app/navigation";
  import { laneSpan, type Lane } from "$lib/chats/lanes";
  import { clock } from "$lib/clock.svelte";
  import Button from "$lib/components/Button.svelte";
  import type { ChatRow, ChildChat } from "$lib/messages/rows";
  import { answersAddress } from "./addresses";
  import { childModel } from "./childModel";
  import LaneRow from "./LaneRow.svelte";

  interface Props {
    chat: ChatRow;
    lanes: Lane[];
    /** The children that share a prompt. */
    comparisons: ChildChat[][];
    wantedLaneID?: string;
    wantedCallID?: string;
  }

  /** The subagents and child chats of one turn. */
  let { chat, lanes, comparisons, wantedLaneID, wantedCallID }: Props = $props();

  const span = $derived(lanes.length > 1 ? laneSpan(lanes, clock.now) : undefined);

  const names = new Intl.ListFormat("en-IE");
</script>

<ul>
  {#each lanes as lane (lane.id)}
    <li><LaneRow {lane} {span} isWanted={lane.id === wantedLaneID} wantedCallID={lane.id === wantedLaneID ? wantedCallID : undefined} /></li>
  {/each}
  {#each comparisons as children (children[0].id)}
    <li class="comparison">
      <span>Same prompt: {names.format(children.map(childModel))}</span>
      <!-- eslint-disable-next-line svelte/no-navigation-without-resolve -- answersAddress resolves it -->
      <Button isSmall onclick={() => goto(answersAddress(chat.id, children[0].id))}>Compare</Button>
    </li>
  {/each}
</ul>

<style>
  ul {
    border: 1px solid var(--border);
    border-radius: var(--radius-medium);
    container-type: inline-size;
  }

  li + li {
    border-top: 1px solid var(--border);
  }

  .comparison {
    min-height: 34px;
    padding: 4px 6px 4px 38px;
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
