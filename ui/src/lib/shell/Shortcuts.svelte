<script lang="ts">
  import { tick } from "svelte";
  import { goto } from "$app/navigation";
  import { page } from "$app/state";
  import { entryAddress } from "$lib/changes/chatAddresses";
  import type { ListEntry } from "$lib/chats/listEntries";
  import { neighbourEntry, nextWaitingEntry } from "$lib/chats/neighbours";
  import Button from "$lib/components/Button.svelte";
  import Icon from "$lib/components/Icon.svelte";
  import ShortcutList from "$lib/components/ShortcutList.svelte";
  import { isShortcut } from "$lib/shortcuts";
  import { chatGroups, chatList } from "./chatList.svelte";
  import { openChat } from "./openChat.svelte";

  /** The keys that move between chats, and the list of every key. */
  let isListOpen = $state(false);

  function isTextField(target: EventTarget | null): boolean {
    return target instanceof Element && target.closest("textarea, input:not([type=radio], [type=checkbox])") !== null;
  }

  function handleKey(event: KeyboardEvent): void {
    if (event.defaultPrevented || event.isComposing || document.querySelector("dialog[open]")) return;
    // A child is not in the list, so its parent stands for it.
    const openID = openChat.row?.child?.parent_chat_id ?? page.params.id;
    if (isShortcut(event, "list") && !isTextField(event.target)) isListOpen = true;
    else if (isShortcut(event, "nextChat")) move(event, neighbourEntry(chatGroups(), chatList.foldedGroups, openID, 1));
    else if (isShortcut(event, "previousChat")) move(event, neighbourEntry(chatGroups(), chatList.foldedGroups, openID, -1));
    else if (isShortcut(event, "nextWaitingChat")) move(event, nextWaitingEntry(chatGroups(), openID));
    else return;
    event.preventDefault();
  }

  /** A key that is held down moves once, because each chat that is passed would be loaded. */
  function move(event: KeyboardEvent, entry: ListEntry | undefined): void {
    if (entry && !event.repeat) void open(entry);
  }

  async function open(entry: ListEntry): Promise<void> {
    // eslint-disable-next-line svelte/no-navigation-without-resolve -- entryAddress resolves it
    await goto(entryAddress(entry));
    await tick();
    document.querySelector(`[data-entry="${CSS.escape(entry.id)}"]`)?.scrollIntoView({ block: "nearest" });
  }

  function openAsModal(dialog: HTMLDialogElement): void {
    dialog.showModal();
  }

  function closeFromOutside(event: MouseEvent & { currentTarget: HTMLDialogElement }): void {
    if (event.target === event.currentTarget) event.currentTarget.close();
  }
</script>

<svelte:window onkeydown={handleKey} />

{#if isListOpen}
  <dialog aria-label="Shortcuts" onclose={() => (isListOpen = false)} onclick={closeFromOutside} {@attach openAsModal}>
    <div>
      <header>
        <h2>Shortcuts</h2>
        <Button variant="quiet" isSquare aria-label="Close" onclick={() => (isListOpen = false)}><Icon name="close" /></Button>
      </header>
      <ShortcutList />
    </div>
  </dialog>
{/if}

<style>
  dialog {
    width: min(360px, 100vw - 32px);
    margin: auto;
    padding: 0;
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-large);
    background: var(--background);
    box-shadow: var(--shadow-large);
    color: var(--text);

    &::backdrop {
      background: oklch(0.2 0.01 270 / 0.3);
    }
  }

  div {
    padding: 12px 16px 14px;
  }

  header {
    margin: 0 -6px 4px 0;
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  h2 {
    font-size: calc(15px * var(--text-scale));
    font-weight: 600;
  }
</style>
