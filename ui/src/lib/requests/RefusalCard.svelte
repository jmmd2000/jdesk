<script lang="ts">
  import { resolve } from "$app/paths";
  import { findRefusal } from "$lib/chats/approvals";
  import { chatTitle } from "$lib/chats/labels";
  import AskFrame from "$lib/components/AskFrame.svelte";
  import Button from "$lib/components/Button.svelte";
  import type { OpenRequest } from "$lib/data/rowStore";
  import { helper } from "$lib/helper.svelte";
  import type { ChatRow } from "$lib/messages/rows";
  import { AnswerGuard } from "./answerGuard.svelte";
  import { Answering } from "./answering.svelte";

  /** Stands in for a request that can't be shown as it is. It can only be refused. */
  let { request, chat, isOnDesk }: { request: OpenRequest; chat: ChatRow; isOnDesk: boolean } = $props();

  // A card belongs to one request for as long as it exists.
  // svelte-ignore state_referenced_locally
  const answering = new Answering(request.row.id);
  const guard = new AnswerGuard();
  const agent = $derived(helper.rows.askingAgent(request.row));
  const refusal = $derived(request.type === "approval" ? findRefusal(request.row.options) : undefined);

  /** An approval with no clear way to say no is refused by stopping its turn. */
  function refuse(): Promise<void> {
    const { id, chat_id: chatID, turn_id: turnID } = request.row;
    if (request.type === "question") return helper.actions.answerQuestion(id, { action: "decline" });
    return refusal ? helper.actions.answerApproval(id, refusal.optionId) : helper.actions.cancelTurn(chatID, turnID);
  }

  function label(): string {
    if (request.type === "question") return "Decline";
    return refusal ? "Deny" : "Stop";
  }
</script>

{#if request.row.answered_at === null}
  <div {@attach guard.watch}>
    <AskFrame label={chatTitle(chat)} {agent} isPlain={isOnDesk}>
      {#snippet header()}
        {#if isOnDesk}<a href={resolve("/chat/[id]", { id: chat.id })}>{chatTitle(chat)}</a>{:else}<h3>This request can't be shown</h3>{/if}
      {/snippet}
      {#if isOnDesk}<p>This request can't be shown</p>{/if}
      {#if answering.problem}<p role="alert">{answering.problem}</p>{/if}
      {#snippet footer()}
        <Button disabled={answering.isSending} aria-disabled={!guard.isReady} onclick={event => guard.allowsClick(event) && void answering.send(refuse)}>{label()}</Button>
      {/snippet}
    </AskFrame>
  </div>
{/if}

<style>
  /* On the Desk the card is as high as its row. */
  div {
    display: grid;
  }

  a {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-weight: 600;
    text-decoration: none;

    &:hover {
      text-decoration: underline;
      text-underline-offset: 2px;
    }
  }

  p {
    font-size: calc(13px * var(--text-scale));
    color: var(--text-secondary);
  }
</style>
