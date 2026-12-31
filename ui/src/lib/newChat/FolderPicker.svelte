<script lang="ts">
  import { folderGroups, isFullPath } from "$lib/chats/folders";
  import { shortenPath } from "$lib/chats/labels";
  import Button from "$lib/components/Button.svelte";
  import Icon from "$lib/components/Icon.svelte";
  import { helper } from "$lib/helper.svelte";

  let { folder, isOpen = $bindable(), choose }: { folder: string; isOpen: boolean; choose: (folder: string) => void } = $props();

  let text = $state("");
  let picker: HTMLElement;

  const typedPath = $derived(isFullPath(text.trim()) ? text.trim() : null);
  const groups = $derived(folderGroups(helper.rows.listProjects(), helper.rows.listChats(), text));

  function open(): void {
    text = "";
    isOpen = !isOpen;
  }

  function close(): void {
    isOpen = false;
    picker.querySelector("button")?.focus();
  }

  function pick(path: string): void {
    choose(path);
    close();
  }

  function closeFromOutside(event: PointerEvent): void {
    if (!(event.target instanceof Node && picker.contains(event.target))) isOpen = false;
  }

  function moveFocus(list: HTMLElement, step: 1 | -1): void {
    const stops = [...list.querySelectorAll<HTMLElement>("input, button")];
    const current = stops.findIndex(stop => stop === document.activeElement);
    stops[(current + step + stops.length) % stops.length]?.focus();
  }

  /** Enter in the box takes the path that was typed, or the first folder in the list. */
  function handleKey(event: KeyboardEvent & { currentTarget: HTMLElement }): void {
    const firstPath = typedPath ?? groups[0]?.paths[0];
    if (event.key === "ArrowDown") moveFocus(event.currentTarget, 1);
    else if (event.key === "ArrowUp") moveFocus(event.currentTarget, -1);
    else if (event.key === "Escape") close();
    else if (event.key === "Enter" && event.target instanceof HTMLInputElement && firstPath) pick(firstPath);
    else return;
    event.preventDefault();
  }
</script>

<svelte:window onpointerdown={closeFromOutside} />

<div class="picker" bind:this={picker}>
  <Button aria-haspopup="dialog" aria-expanded={isOpen} aria-label="Folder: {folder === '' ? 'none' : shortenPath(folder)}" onclick={open}>
    <Icon name="folder" /><span>{folder === "" ? "Folder" : shortenPath(folder)}</span><Icon name="down" />
  </Button>
  {#if isOpen}
    <div class="list" role="dialog" aria-label="Folder" tabindex="-1" onkeydown={handleKey}>
      <input type="text" placeholder="Find or type a path" aria-label="Find or type a path" autocomplete="off" spellcheck="false" bind:value={text} {@attach input => input.focus()} />
      {#if typedPath}
        <button type="button" onclick={() => pick(typedPath)}><Icon name="folder" /><span>{typedPath}</span></button>
      {/if}
      {#each groups as group (group.label)}
        <h3>{group.label}</h3>
        {#each group.paths as path (path)}
          <button type="button" aria-current={path === folder} onclick={() => pick(path)}>
            <Icon name={path === folder ? "check" : "folder"} /><span>{shortenPath(path)}</span>
          </button>
        {/each}
      {/each}
    </div>
  {/if}
</div>

<style>
  .picker {
    position: relative;
    min-width: 0;

    & > :global(button) {
      max-width: 100%;
    }
  }

  span {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .list {
    position: absolute;
    z-index: 4;
    top: calc(100% + 4px);
    left: 0;
    width: min(360px, 100vw - 32px);
    max-height: min(400px, 45dvh);
    padding: 4px;
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-medium);
    background: var(--background);
    box-shadow: var(--shadow-medium);
    overflow: hidden auto;
    animation: land 160ms var(--ease);

    & button {
      width: 100%;
      height: 30px;
      padding: 0 8px;
      border-radius: var(--radius-tiny);
      display: flex;
      align-items: center;
      gap: 8px;
      font-size: calc(13px * var(--text-scale));
      text-align: left;

      & :global(svg) {
        color: var(--text-tertiary);
      }

      &:hover,
      &:focus-visible {
        outline: none;
        background: var(--fill);
      }

      @media (width < 720px) {
        height: 44px;
        font-size: calc(15px * var(--text-scale));
      }
    }
  }

  input {
    width: 100%;
    height: 32px;
    padding: 0 8px;
    border: 1px solid var(--border);
    border-radius: var(--radius-tiny);
    outline: none;
    background: var(--background);
    font-size: calc(13px * var(--text-scale));

    &:focus {
      border-color: var(--text-tertiary);
    }

    &::placeholder {
      color: var(--text-tertiary);
    }

    @media (width < 720px) {
      height: 44px;
      font-size: calc(16px * var(--text-scale));
    }
  }

  h3 {
    height: 28px;
    padding: 0 8px;
    display: flex;
    align-items: center;
    font-size: calc(12px * var(--text-scale));
    font-weight: 500;
    color: var(--text-tertiary);

    @media (width < 720px) {
      font-size: calc(13px * var(--text-scale));
    }
  }

  @keyframes land {
    from {
      opacity: 0;
      transform: translateY(4px);
    }
  }
</style>
