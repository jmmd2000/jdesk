<script lang="ts">
  import { onDestroy } from "svelte";
  import AskFrame from "$lib/components/AskFrame.svelte";
  import Button from "$lib/components/Button.svelte";
  import { ChatSender } from "$lib/composer/chatSender.svelte";
  import type { Draft } from "$lib/composer/drafts.svelte";
  import { ignoreHeldKey, PressGuard } from "$lib/composer/pressGuard.svelte";
  import SendObstacles from "$lib/composer/SendObstacles.svelte";
  import { describeSendProblem } from "$lib/data/problems";
  import type { ChatRow } from "$lib/messages/rows";
  import type { AnswersMessage } from "./answers";

  interface Props {
    chat: ChatRow;
    draft: Draft;
    sendLabel?: string;
    /** It changes only with `onupdate`. */
    message: AnswersMessage;
    /** The page has other answers by now. */
    isOld: boolean;
    onupdate: () => void;
    onsent: (message: AnswersMessage) => void;
    onclose: () => void;
  }

  /** The message with the answers of a page, as it goes to the chat. Nothing else sends them. */
  let { chat, draft, message, sendLabel = "Send", isOld, onupdate, onsent, onclose }: Props = $props();

  // svelte-ignore state_referenced_locally
  const sender = new ChatSender(() => chat, draft);
  const guard = new PressGuard();
  let isSending = $state(false);
  let problem = $state<string | null>(null);

  // A press can be meant for what was there before the text, or before a button moved.
  $effect(() => {
    void message;
    void isOld;
    guard.restart();
    return () => guard.stop();
  });

  onDestroy(() => sender.trust.request?.answer(false));

  function openAsModal(dialog: HTMLDialogElement): void {
    dialog.showModal();
  }

  async function send(): Promise<void> {
    if (isSending) return;
    const sending = message;
    isSending = true;
    problem = null;
    try {
      const isSent = await sender.send({ text: sending.text, attachments: [] });
      if (!isSent) return;
      draft.forgetPromptID();
      onsent(sending);
    } catch (error) {
      problem = describeSendProblem(error);
    } finally {
      isSending = false;
    }
  }

  function press(event: MouseEvent): void {
    if (guard.allowsClick(event)) void send();
  }
</script>

<dialog aria-label="Your answers" {onclose} {@attach openAsModal}>
  <SendObstacles {chat} {sender} bind:problem resend={send} />
  <AskFrame label="Your answers" isPlain>
    {#snippet header()}<h3>Your answers</h3>{/snippet}
    <!-- The text scrolls, so the keyboard has to reach it. -->
    <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
    <pre tabindex="0" aria-label="Text to send">{message.text}</pre>
    {#if problem}<p role="alert">{problem}</p>{/if}
    {#snippet footer()}
      {#if isOld}
        <span role="status">The page has newer answers</span>
        <Button disabled={isSending} onclick={onupdate}>Update</Button>
      {/if}
      <Button onclick={onclose}>Cancel</Button>
      <div role="presentation" onpointerdown={() => guard.startPress()} onkeydown={ignoreHeldKey}>
        <Button variant="primary" disabled={isSending} aria-disabled={!guard.isReady} onclick={press}>{sendLabel}</Button>
      </div>
    {/snippet}
  </AskFrame>
</dialog>

<style>
  dialog {
    width: min(560px, 100vw - 32px);
    margin: auto;
    padding: 0;
    border: 0;
    border-radius: var(--radius-large);
    background: none;
    box-shadow: var(--shadow-large);
    color: var(--text);

    &::backdrop {
      background: oklch(0.2 0.01 270 / 0.3);
    }
  }

  pre {
    max-height: 50dvh;
    padding: 10px 12px;
    border: 1px solid var(--border);
    border-radius: var(--radius-small);
    background: var(--background-subtle);
    overflow: hidden auto;
    font: 400 calc(12.5px * var(--text-scale))/1.6 var(--mono);
    letter-spacing: 0;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }

  p {
    margin-top: 8px;
    font-size: calc(13px * var(--text-scale));
    font-weight: 500;
  }

  span {
    flex: 1;
    align-self: center;
    font-size: calc(13px * var(--text-scale));
    color: var(--text-secondary);

    @media (width < 720px) {
      flex-basis: 100%;
    }
  }

  /* The wait is too short to show. */
  div {
    min-width: 0;
  }

  div > :global(button) {
    max-width: 100%;
    height: auto;
    min-height: 28px;
    white-space: normal;
    overflow-wrap: anywhere;
    text-align: left;
  }

  div > :global(button[aria-disabled="true"]:enabled) {
    opacity: 1;
  }
</style>
