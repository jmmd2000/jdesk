<script lang="ts">
  import type { ThreadItem } from "$lib/chats/thread";
  import Notice from "$lib/components/Notice.svelte";
  import type { ChatRow } from "$lib/messages/rows";
  import ApprovalCard from "$lib/requests/ApprovalCard.svelte";
  import QuestionCard from "$lib/requests/QuestionCard.svelte";
  import Fold from "./Fold.svelte";
  import Markdown from "./Markdown.svelte";
  import SegmentLine from "./SegmentLine.svelte";
  import ToolGroup from "./ToolGroup.svelte";
  import ToolRow from "./ToolRow.svelte";
  import TurnStatus from "./TurnStatus.svelte";

  let { chat, items }: { chat: ChatRow; items: ThreadItem[] } = $props();

  /** With several approvals open, the keys answer the oldest. */
  const approvalWithKeys = $derived(items.find(item => item.type === "approval" && item.approval.answered_at === null)?.key);

  const statusLabels = { working: "Working", stalled: "Stalled", stopping: "Stopping" };
</script>

{#each items as item (item.key)}
  <div class={item.type}>
    {#if item.type === "segment"}
      <SegmentLine agent={item.agent} isContinued={item.isContinued} startedAt={item.startedAt} />
    {:else if item.type === "prompt"}
      <p>{item.text}</p>
    {:else if item.type === "handover"}
      <Fold label="Handover" texts={[item.text]} />
    {:else if item.type === "reply"}
      <Markdown text={item.text} />
      {#if item.thoughts.length > 0}<Fold label="Thinking" texts={item.thoughts} />{/if}
    {:else if item.type === "thoughts"}
      <Fold label="Thinking" texts={item.thoughts} />
    {:else if item.type === "tools"}
      <ToolGroup toolCalls={item.toolCalls} subagentCount={item.subagentCount} />
    {:else if item.type === "runningTool"}
      <div class="box"><ToolRow toolCall={item.toolCall} /></div>
    {:else if item.type === "approval"}
      <ApprovalCard approval={item.approval} {chat} hasKeys={item.key === approvalWithKeys} />
    {:else if item.type === "question"}
      <QuestionCard question={item.question} {chat} />
    {:else if item.type === "working"}
      <TurnStatus label={statusLabels[item.status]} startedAt={item.startedAt} tone={item.status === "stalled" ? "warning" : "accent"} />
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
    margin-top: 20px;
  }

  .reply,
  .ending,
  .working {
    margin-top: 12px;
  }

  .tools,
  .runningTool,
  .approval,
  .question {
    margin-top: 8px;
  }

  /* An open request stands clear of what is above it. */
  .approval:has(> :global(div > section)),
  .question:has(> :global(section)) {
    margin-top: 12px;
  }

  .reply + .tools,
  .reply + .runningTool,
  .prompt + .tools,
  .prompt + .runningTool {
    margin-top: 12px;
  }

  p {
    padding: 9px 14px;
    border: 1px solid var(--border);
    border-radius: var(--radius-large);
    background: var(--background-subtle);
    font-weight: 500;
    white-space: pre-wrap;
    overflow-wrap: anywhere;

    @media (width < 720px) {
      padding: 10px 14px;
    }
  }

  .box {
    border: 1px solid var(--border);
    border-radius: var(--radius-medium);

    /* The border is part of the row's height. */
    & > :global(div) {
      height: 32px;

      @media (width < 720px) {
        height: 42px;
      }
    }
  }
</style>
