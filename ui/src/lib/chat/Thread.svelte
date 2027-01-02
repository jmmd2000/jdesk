<script lang="ts">
  import ArtefactCard from "$lib/artefacts/ArtefactCard.svelte";
  import type { ThreadItem } from "$lib/chats/thread";
  import CopyButton from "$lib/components/CopyButton.svelte";
  import Notice from "$lib/components/Notice.svelte";
  import type { ChatRow, ToolCallRow } from "$lib/messages/rows";
  import RequestView from "$lib/requests/RequestView.svelte";
  import LaneList from "$lib/subagents/LaneList.svelte";
  import MessageView from "./MessageView.svelte";
  import SegmentLine from "./SegmentLine.svelte";
  import ToolGroup from "./ToolGroup.svelte";
  import ToolRow from "./ToolRow.svelte";
  import TurnStatus from "./TurnStatus.svelte";

  interface Props {
    chat: ChatRow;
    items: ThreadItem[];
    /** The call to scroll to. */
    wantedCall?: ToolCallRow;
    /** The subagent whose lane to scroll to. */
    wantedSubagentID?: string;
    /** The key of the thing to scroll to for a message. */
    wantedMessageKey?: string;
    /** The first message has a project's summary in front of it, and not a handover. */
    hasSummary: boolean;
  }

  let { chat, items, wantedCall, wantedSubagentID, wantedMessageKey, hasSummary }: Props = $props();

  /** The lane finds the place to scroll to in itself. */
  const wantedLaneID = $derived(wantedCall?.subagent_id ?? wantedSubagentID);
  const wantedKey = $derived(
    wantedCall && !wantedLaneID ? items.find(item => item.key === wantedCall.id || (item.type === "tools" && item.toolCalls.some(call => call.id === wantedCall.id)))?.key : undefined
  );
  const firstHandover = $derived(items.find(item => item.type === "handover")?.key);

  /** With several approvals open, the keys answer the oldest. */
  const approvalWithKeys = $derived(items.find(item => item.type === "approval" && item.approval.answered_at === null)?.key);

  const statusLabels = { working: "Working", stalled: "Stalled", stopping: "Stopping" };
</script>

{#each items as item (item.key)}
  <div class={[item.type, { isInTurn: item.type === "prompt" && item.isInTurn }]} data-wanted={item.key === (wantedKey ?? wantedMessageKey) ? "" : undefined}>
    {#if item.type === "segment"}
      <SegmentLine agent={item.agent} before={item.before} start={item.start} startedAt={item.startedAt} />
    {:else if item.type === "shortened"}
      <TurnStatus label="The history starts part-way" />
    {:else if item.type === "prompt" || item.type === "handover" || item.type === "reply" || item.type === "thoughts"}
      <MessageView {item} isWanted={item.key === wantedMessageKey} handoverLabel={hasSummary && item.key === firstHandover ? "Summary" : "Handover"} />
      {#if item.type === "reply" && item.isFinished}<div class="copy"><CopyButton text={item.text} /></div>{/if}
    {:else if item.type === "tools"}
      <ToolGroup toolCalls={item.toolCalls} writes={item.writes} wantedCallID={item.key === wantedKey ? wantedCall?.id : undefined} />
    {:else if item.type === "lanes"}
      <LaneList {chat} turn={item.turn} reply={item.reply} lanes={item.lanes} comparisons={item.comparisons} {wantedLaneID} wantedCallID={wantedCall?.id} />
    {:else if item.type === "artefact"}
      <ArtefactCard artefact={item.artefact.row} version={item.version} />
    {:else if item.type === "runningTool"}
      <div class="box"><ToolRow toolCall={item.toolCall} writes={item.writes} /></div>
    {:else if item.type === "approval"}
      <RequestView request={{ type: "approval", row: item.approval }} {chat} hasKeys={item.key === approvalWithKeys} />
    {:else if item.type === "question"}
      <RequestView request={{ type: "question", row: item.question }} {chat} />
    {:else if item.type === "working"}
      {#if item.status !== "lanesWorking"}<TurnStatus label={statusLabels[item.status]} startedAt={item.startedAt} tone={item.status === "stalled" ? "warning" : "accent"} />{/if}
    {:else if item.status === "failed"}
      <Notice title="The turn failed">{item.error}</Notice>
    {:else}
      <TurnStatus label={item.status === "cancelled" ? "Cancelled" : "Cut short"} />
    {/if}
  </div>
{/each}

<style>
  .segment,
  .prompt {
    margin-top: var(--gap-turn);
  }

  /* The room is the prompt's own. A step that comes in between would change the margin of the next one a frame late. */
  .prompt:not(.isInTurn) {
    margin-bottom: var(--gap-prompt);
  }

  /* A message that went into a turn starts no new one. */
  .prompt.isInTurn {
    margin-top: var(--gap-prompt);
  }

  /* The line of the chat's start belongs to the prompt under it. */
  .segment + .prompt {
    margin-top: var(--gap-prompt);
  }

  .shortened,
  .reply,
  .thoughts,
  .tools,
  .lanes,
  .artefact,
  .runningTool,
  .approval,
  .question,
  .ending,
  .working {
    margin-top: var(--gap-step);
  }

  .prompt + :not(.prompt) {
    margin-top: var(--gap-prompt);
  }

  /* What the agent did between two texts stays close together. */
  .thoughts,
  .tools,
  .lanes,
  .artefact,
  .runningTool,
  .approval:not(:has(> :global(div > section))),
  .question:not(:has(> :global(div > section))) {
    & + :is(.thoughts, .tools, .lanes, .artefact, .runningTool, .working),
    & + :is(.approval, .question):not(:has(> :global(div > section))) {
      margin-top: 6px;
    }
  }

  /* A step has the same margin after a prompt as after another step. */
  .prompt + :is(.thoughts, .tools, .lanes, .artefact, .runningTool, .working) {
    margin-top: 6px;
  }

  .reply {
    position: relative;
  }

  /* In the space under the reply, so nothing moves when it shows. Its text starts where the reply does. */
  .copy {
    position: absolute;
    top: 100%;
    left: -9px;
    opacity: 0;
    transition: opacity 120ms var(--ease);

    .reply:hover > &,
    &:focus-within {
      opacity: 1;
    }

    @media (pointer: coarse) {
      position: static;
      margin: 4px 0 -16px -13px;
      opacity: 1;
    }
  }

  /* The message that a search led to. */
  .reply[data-wanted] {
    border-radius: 1px;
    background: var(--fill);
    box-shadow: 0 0 0 8px var(--fill);
  }

  .prompt[data-wanted] > :global(.card) {
    border-color: var(--text-tertiary);
    background: var(--fill);
  }

  /* A call and the status that takes its place use the same room. */
  .working,
  .runningTool {
    --running-height: 34px;

    min-height: var(--running-height);
    display: grid;
    align-items: center;

    @media (width < 720px) {
      --running-height: 44px;
    }
  }

  .box {
    min-width: 0;
    padding: 0 10px;
    border: 1px solid var(--border);
    border-radius: var(--radius-medium);

    & > :global(.row) {
      height: calc(var(--running-height) - 2px);
    }

    &:has(> :global(button[aria-expanded="true"])) {
      padding-inline: 0;
      border-color: transparent;
    }
  }
</style>
