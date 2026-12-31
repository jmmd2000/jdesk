<script lang="ts">
  import { answerButtons, approvalOutcome, approvalSentence, showUnseen } from "$lib/chats/approvals";
  import { agentNames, shortenPath } from "$lib/chats/labels";
  import Button from "$lib/components/Button.svelte";
  import { helper } from "$lib/helper.svelte";
  import type { ApprovalRow, ChatRow } from "$lib/messages/rows";
  import AnsweredLine from "./AnsweredLine.svelte";
  import { AnswerGuard } from "./answerGuard.svelte";
  import { Answering } from "./answering.svelte";
  import RequestCard from "./RequestCard.svelte";

  /** `hasKeys` is for the one approval that Y and N answer. */
  let { approval, chat, isOnDesk = false, hasKeys = false }: { approval: ApprovalRow; chat: ChatRow; isOnDesk?: boolean; hasKeys?: boolean } = $props();

  // A card belongs to one request for as long as it exists.
  // svelte-ignore state_referenced_locally
  const answering = new Answering(approval.id);
  const guard = new AnswerGuard();
  /** These two stay the same while other rows change, so the pause starts again only when it has to. */
  const row = $derived(approval);
  const isFirst = $derived(hasKeys);
  /** A child's request shows in its parent too. */
  const asker = $derived(helper.rows.findChat(approval.chat_id) ?? chat);
  const sentence = $derived(approvalSentence(approval, asker.agent ? agentNames[asker.agent] : "The agent", asker.id === chat.id ? undefined : asker));
  const buttons = $derived(answerButtons(approval.options));
  const wanted = $derived(showUnseen(approval.command ?? approval.title));
  const place = $derived(approval.locations.length > 0 ? approval.locations.map(showUnseen).join("\n") : `In ${shortenPath(asker.folder)}`);

  $effect(() => {
    void row;
    void isFirst;
    guard.restart();
  });

  function answer(optionID: string): void {
    void answering.send(() => helper.actions.answerApproval(approval.id, optionID));
  }

  function isTyping(target: EventTarget | null): boolean {
    return target instanceof Element && target.closest("input, textarea") !== null;
  }

  function handleKey(event: KeyboardEvent): void {
    if (!hasKeys || approval.answered_at !== null || event.repeat || event.ctrlKey || event.altKey || event.metaKey) return;
    if (isTyping(event.target)) return;
    const button = buttons.find(candidate => candidate.key === event.key.toUpperCase());
    if (!button || !guard.allowsKey()) return;
    event.preventDefault();
    answer(button.optionID);
  }

  /** Takes the keyboard from an empty message box, so the keys work at once. A message half written keeps it. */
  function takeKeyboard(card: HTMLElement): void {
    if (!hasKeys) return;
    const focused = document.activeElement;
    const isFree = focused === document.body || (focused instanceof HTMLTextAreaElement && focused.value === "");
    if (isFree) card.focus({ preventScroll: true });
  }
</script>

<svelte:window onkeydown={handleKey} />

{#if approval.answered_at === null}
  <div class={{ isOnDesk }} tabindex="-1" {@attach guard.watch} {@attach takeKeyboard}>
    <RequestCard {chat} {sentence} askedAt={approval.asked_at} {isOnDesk} problem={answering.problem}>
      <pre>{wanted}</pre>
      <p>{place}</p>
      {#snippet footer()}
        {#each buttons as button (button.optionID)}
          <Button
            variant={button.isPrimary ? "primary" : "plain"}
            data-key={button.key}
            disabled={answering.isSending}
            aria-disabled={!guard.isReady}
            onclick={event => guard.allowsClick(event) && answer(button.optionID)}
          >
            <span>{button.label}</span>{#if hasKeys && button.key}<kbd>{button.key}</kbd>{/if}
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
    outline: none;

    &.isOnDesk {
      display: grid;

      /* A long option gets the first line, and the plain yes and no share the next. */
      & :global(footer button:not([data-key])) {
        flex: 1 1 100%;
        justify-content: center;
        order: -1;
      }
    }

    & :global(footer button) {
      max-width: 100%;
    }

    @media (width < 720px) {
      & :global(footer button) {
        flex: 1 1 auto;
        justify-content: center;
      }

      & :global(footer button:not([data-key])) {
        flex-basis: 100%;
        order: -1;
      }
    }
  }

  pre {
    max-height: 40dvh;
    padding: 7px 10px;
    border: 1px solid var(--border);
    border-radius: var(--radius-small);
    background: var(--background-subtle);
    overflow: hidden auto;
    font: 500 13px/1.5 var(--mono);
    letter-spacing: 0;
    white-space: pre-wrap;
    overflow-wrap: anywhere;

    .isOnDesk & {
      max-height: 140px;
    }

    @media (width < 720px) {
      font-size: 14px;
    }
  }

  p {
    margin-top: 6px;
    font-size: 12.5px;
    color: var(--text-tertiary);
    white-space: pre-wrap;
    overflow-wrap: anywhere;

    @media (width < 720px) {
      font-size: 13px;
    }
  }

  span {
    overflow: hidden;
    text-overflow: ellipsis;
  }

  kbd {
    padding: 0 4px;
    border: 1px solid color-mix(in oklch, currentColor 28%, transparent);
    border-radius: 4px;
    font: 500 11px/16px var(--mono);
    letter-spacing: 0;
    opacity: 0.8;

    @media (width < 720px) {
      display: none;
    }
  }
</style>
