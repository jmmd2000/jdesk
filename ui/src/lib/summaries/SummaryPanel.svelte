<script lang="ts">
  import TurnStatus from "$lib/chat/TurnStatus.svelte";
  import { canWriteSummary } from "$lib/chats/summaries";
  import { formatWhen } from "$lib/chats/times";
  import { clock } from "$lib/clock.svelte";
  import Button from "$lib/components/Button.svelte";
  import { describeProblem } from "$lib/data/problems";
  import { helper } from "$lib/helper.svelte";
  import Panel from "$lib/shell/Panel.svelte";
  import { openChat } from "$lib/shell/openChat.svelte";
  import SummaryText from "./SummaryText.svelte";
  import { summaryWork } from "./summaryWork.svelte";
  import { summaryWriter } from "./summaryWriter";

  const chat = $derived(openChat.row);
  const summary = $derived(chat && helper.rows.newestSummary(candidate => candidate.chat_id === chat.id));
  const askedAt = $derived(chat && summaryWork.askedAt(chat.id));

  /** Why the helper refused to write one, and for which chat. */
  let refused = $state.raw<{ chatID: string; reason: string } | null>(null);
  const reason = $derived(chat && (refused?.chatID === chat.id ? refused.reason : summaryWork.problemOf(chat.id)));

  async function write(chatID: string): Promise<void> {
    refused = null;
    try {
      await helper.actions.writeSummary(chatID);
    } catch (error) {
      refused = { chatID, reason: `${describeProblem(error)}.` };
    }
  }
</script>

<Panel panel="summary" note={summary ? `${summaryWriter(summary)} · ${formatWhen(summary.written_at, clock.minute)}` : undefined}>
  {#snippet controls()}
    {#if chat && canWriteSummary(chat) && askedAt === undefined}<span><Button isSmall onclick={() => write(chat.id)}>Write</Button></span>{/if}
  {/snippet}

  <div class="content">
    {#if askedAt !== undefined}
      <div class="writing"><TurnStatus label="Writing" startedAt={askedAt} tone="accent" /></div>
    {:else if reason}
      <p role="alert">The summary isn't written. {reason}</p>
    {/if}
    {#if summary}
      <SummaryText raw={summary.raw} />
      {#if summary.parts > 1}<p>Read in {summary.parts} parts</p>{/if}
    {:else if askedAt === undefined && !reason}
      <p>{chat ? "No summary yet" : "No open chat"}</p>
    {/if}
  </div>
</Panel>

<style>
  span {
    margin-left: auto;
    padding-right: 4px;
  }

  .content {
    padding: 0 8px 4px;
  }

  .writing {
    margin-bottom: 4px;
  }

  p {
    padding: 4px 0;
    font-size: calc(13px * var(--text-scale));
    color: var(--text-tertiary);

    &[role="alert"] {
      color: var(--text-secondary);
    }
  }
</style>
