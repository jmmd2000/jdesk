<script lang="ts">
  import { chatTitle } from "$lib/chats/labels";
  import AskFrame from "$lib/components/AskFrame.svelte";
  import Button from "$lib/components/Button.svelte";
  import { chatFiling } from "./chatFiling.svelte";

  const chat = $derived(chatFiling.renamed);
  let title = $derived(chat ? chatTitle(chat) : "");

  function openAsModal(dialog: HTMLDialogElement): void {
    dialog.showModal();
    dialog.querySelector("input")?.select();
  }

  function handleSubmit(event: SubmitEvent): void {
    event.preventDefault();
    if (chat) void chatFiling.rename(chat, title);
  }
</script>

{#if chat}
  <dialog aria-label="Rename chat" onclose={() => chatFiling.cancelRename()} {@attach openAsModal}>
    <form onsubmit={handleSubmit}>
      <AskFrame label="Rename chat" isPlain>
        {#snippet header()}<h3>Rename chat</h3>{/snippet}
        <input aria-label="Title" maxlength="200" autocomplete="off" placeholder={chat.title ?? ""} bind:value={title} />
        {#if chatFiling.renameProblem}<p role="alert">{chatFiling.renameProblem}</p>{/if}
        {#snippet footer()}
          <Button onclick={() => chatFiling.cancelRename()}>Cancel</Button>
          <Button variant="primary" type="submit">Rename</Button>
        {/snippet}
      </AskFrame>
    </form>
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

  input {
    width: 100%;
    height: 36px;
    padding: 0 12px;
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-medium);
    background: var(--background);
    font: inherit;
    font-size: calc(14px * var(--text-scale));
    color: var(--text);

    @media (width < 720px) {
      height: 44px;
      font-size: calc(16px * var(--text-scale));
    }
  }

  p {
    margin-top: 8px;
    font-size: calc(13px * var(--text-scale));
    font-weight: 500;
  }
</style>
