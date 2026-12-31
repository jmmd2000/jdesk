<script lang="ts">
  import { answerButtons, approvalOutcome, approvalSentence, showUnseen, type AnswerButton } from "$lib/chats/approvals";
  import { agentNames, shortenPath } from "$lib/chats/labels";
  import Button from "$lib/components/Button.svelte";
  import { helper } from "$lib/helper.svelte";
  import type { ApprovalRow, ChatRow } from "$lib/messages/rows";
  import AnsweredLine from "./AnsweredLine.svelte";
  import { AnswerGuard } from "./answerGuard.svelte";
  import { Answering } from "./answering.svelte";
  import CommandBox from "./CommandBox.svelte";
  import RequestCard from "./RequestCard.svelte";

  /** `hasKeys` is for the one approval that Y and N answer. */
  let { approval, chat, isOnDesk, hasKeys }: { approval: ApprovalRow; chat: ChatRow; isOnDesk: boolean; hasKeys: boolean } = $props();

  // A card belongs to one request for as long as it exists.
  // svelte-ignore state_referenced_locally
  const answering = new Answering(approval.id);
  const guard = new AnswerGuard();
  let isRead = $state(false);
  /** These two stay the same while other rows change, so the pause starts again only when it has to. */
  const row = $derived(approval);
  const isFirst = $derived(hasKeys);
  /** A child's request shows in its parent too. */
  const asker = $derived(helper.rows.findChat(approval.chat_id) ?? chat);
  const agent = $derived(helper.rows.askingAgent(approval));
  const sentence = $derived(approvalSentence(approval, agent ? agentNames[agent] : "The agent", asker.id === chat.id ? undefined : asker));
  const buttons = $derived(answerButtons(approval.options));
  const wanted = $derived(showUnseen(approval.command ?? approval.title));
  const place = $derived(approval.locations.length > 0 ? approval.locations.map(showUnseen).join("\n") : `In ${shortenPath(asker.folder)}`);

  $effect(() => {
    void row;
    void isFirst;
    guard.restart();
  });

  /** The end of a long command can change what it does, so it is allowed only once it has been shown. */
  function canPress(button: AnswerButton): boolean {
    return guard.isReady && (button.isRefusal || isRead);
  }

  function press(button: AnswerButton): void {
    if (!canPress(button)) return;
    void answering.send(() => helper.actions.answerApproval(approval.id, button.optionID));
  }

  function handleKey(event: KeyboardEvent): void {
    if (!hasKeys || approval.answered_at !== null || event.repeat || event.ctrlKey || event.altKey || event.metaKey) return;
    const button = buttons.find(candidate => candidate.key === event.key.toUpperCase());
    if (!button) {
      guard.restartKeys();
      return;
    }
    if (event.defaultPrevented || !guard.allowsKey()) return;
    event.preventDefault();
    press(button);
  }
</script>

<svelte:window onkeydown={handleKey} />

{#if approval.answered_at === null}
  <div class={{ isOnDesk }} {@attach guard.watch}>
    <RequestCard {chat} {agent} {sentence} askedAt={approval.asked_at} {isOnDesk} problem={answering.problem}>
      <CommandBox text={wanted} isShort={isOnDesk} bind:isRead />
      <p>{place}</p>
      {#snippet footer()}
        {#each buttons as button, index (index)}
          <Button
            variant={button.isPrimary ? "primary" : "plain"}
            data-key={button.key}
            disabled={answering.isSending}
            aria-disabled={!canPress(button)}
            onclick={event => guard.allowsClick(event) && press(button)}
          >
            <span>{button.label}</span>{#if hasKeys && button.key}<kbd class={{ isOff: !guard.hasKeys || !canPress(button) }}>{button.key}</kbd>{/if}
          </Button>
        {/each}
      {/snippet}
    </RequestCard>
  </div>
{:else}
  {@const outcome = approvalOutcome(approval)}
  <AnsweredLine icon="terminal" text={wanted} isCode outcome={outcome.label} isRefused={outcome.isDenied} isLate={answering.isLate} />
{/if}

<style>
  div {
    &.isOnDesk {
      display: grid;

      /* A long option gets the first line, and the plain yes and no share the next. */
      & :global(footer button:not([data-key])) {
        flex: 1 1 100%;
        justify-content: center;
        order: -1;
      }
    }

    /* A choice is never cut off. */
    & :global(footer button) {
      max-width: 100%;
      height: auto;
      min-height: 28px;
      padding-block: 3px;
      white-space: normal;
    }

    @media (width < 720px) {
      & :global(footer button) {
        flex: 1 1 auto;
        justify-content: center;
        min-height: 44px;
      }

      & :global(footer button:not([data-key])) {
        flex-basis: 100%;
        order: -1;
      }
    }
  }

  p {
    margin-top: 6px;
    font-size: calc(12.5px * var(--text-scale));
    color: var(--text-tertiary);
    white-space: pre-wrap;
    overflow-wrap: anywhere;

    @media (width < 720px) {
      font-size: calc(13px * var(--text-scale));
    }
  }

  span {
    overflow-wrap: anywhere;
  }

  kbd {
    padding: 0 4px;
    border: 1px solid color-mix(in oklch, currentColor 28%, transparent);
    border-radius: 4px;
    font: 500 calc(11px * var(--text-scale)) / calc(16px * var(--text-scale)) var(--mono);
    letter-spacing: 0;
    opacity: 0.8;

    /* The key keeps its room, so the buttons stay where they are. */
    &.isOff {
      opacity: 0.3;
    }

    @media (width < 720px) {
      display: none;
    }
  }
</style>
