<script lang="ts">
  import { showUnseen } from "$lib/chats/approvals";
  import { chatTitle } from "$lib/chats/labels";
  import AskFrame from "$lib/components/AskFrame.svelte";
  import Button from "$lib/components/Button.svelte";
  import { chatFiling } from "./chatFiling.svelte";

  /** Asks before a chat is deleted for good. */
  const chat = $derived(chatFiling.asked);

  function openAsModal(dialog: HTMLDialogElement): void {
    dialog.showModal();
  }
</script>

{#if chat}
  {@const title = `Delete “${showUnseen(chatTitle(chat))}”?`}
  <dialog aria-label={title} onclose={() => chatFiling.cancelDelete()} {@attach openAsModal}>
    <AskFrame label={title} isPlain>
      {#snippet header()}<h3>{title}</h3>{/snippet}
      <p>
        Its messages, artefacts and summaries are deleted for good.
        {#if chat.origin === "outside"}The original outside jdesk stays, and jdesk won't list it again.{/if}
      </p>
      {#if chatFiling.deleteProblem}<p role="alert">{chatFiling.deleteProblem}</p>{/if}
      {#snippet footer()}
        <Button onclick={() => chatFiling.cancelDelete()}>Cancel</Button>
        <Button variant="primary" disabled={chatFiling.isDeleting} onclick={() => chatFiling.delete(chat)}>Delete</Button>
      {/snippet}
    </AskFrame>
  </dialog>
{/if}

<style>
  dialog {
    width: min(440px, 100vw - 32px);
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

  p {
    font-size: calc(13px * var(--text-scale));
    color: var(--text-secondary);

    &[role="alert"] {
      margin-top: 8px;
      font-weight: 500;
      color: var(--text);
    }

    @media (width < 720px) {
      font-size: calc(14px * var(--text-scale));
    }
  }
</style>
