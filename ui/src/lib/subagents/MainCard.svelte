<script lang="ts">
  import { showUnseen } from "$lib/chats/approvals";
  import { laneStatus, plainLine, type Lane } from "$lib/chats/lanes";
  import AgentMark from "$lib/components/AgentMark.svelte";
  import type { ChatRow, TurnRow } from "$lib/messages/rows";
  import { childModel } from "./childModel";
  import LaneTime from "./LaneTime.svelte";

  interface Props {
    chat: ChatRow;
    turn: TurnRow | undefined;
    /** What it wrote last. */
    reply: string;
    lanes: Lane[];
  }

  /** The agent of the turn, which started the lanes. */
  let { chat, turn, reply, lanes }: Props = $props();

  const agent = $derived(lanes.find(lane => lane.type === "subagent")?.agent ?? chat.agent);
  const openCount = $derived(lanes.filter(lane => laneStatus(lane).endedAt === null).length);
  const line = $derived(turn?.status === "running" && openCount > 0 ? `Waiting for ${openCount} subagent${openCount === 1 ? "" : "s"}` : plainLine(reply));
</script>

<span class="top"
  >{#if agent}<AgentMark {agent} />{/if}<b>Main agent</b></span
>
<span class="line">{showUnseen(line)}</span>
<!-- The chat's model is that of its newest agent. -->
<span class="foot"
  ><span>{agent === chat.agent ? childModel(chat) : ""}</span>{#if turn?.status === "running"}<LaneTime
      status={{ label: "Working", tone: "working", startedAt: turn.started_at, endedAt: null }}
    />{/if}</span
>

<style>
  .top,
  .foot {
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 8px;
  }

  b {
    font-size: calc(14px * var(--text-scale));
    font-weight: 500;
  }

  .line {
    height: 20px;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: calc(13px * var(--text-scale));
    color: var(--text-secondary);
  }

  .foot span {
    font-size: calc(12px * var(--text-scale));
    color: var(--text-tertiary);
  }
</style>
