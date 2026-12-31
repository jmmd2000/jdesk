<script lang="ts">
  import { goto } from "$app/navigation";
  import { resolve } from "$app/paths";
  import { page } from "$app/state";
  import { isWaitingForAnswer } from "$lib/chats/groups";
  import Badge from "$lib/components/Badge.svelte";
  import Button from "$lib/components/Button.svelte";
  import Hills from "$lib/components/Hills.svelte";
  import Icon from "$lib/components/Icon.svelte";
  import Logo from "$lib/components/Logo.svelte";
  import { helper } from "$lib/helper.svelte";
  import { chatList } from "./chatList.svelte";
  import ConnectionBanner from "./ConnectionBanner.svelte";
  import { docks } from "./docks.svelte";

  const waitingCount = $derived(helper.rows.listChats().filter(chat => chat.archived_at === null && isWaitingForAnswer(chat)).length);

  let findField: HTMLInputElement;

  function focusFindField(event: KeyboardEvent): void {
    if (!(event.ctrlKey || event.metaKey) || event.key.toLowerCase() !== "k") return;
    event.preventDefault();
    findField.focus();
  }
</script>

<svelte:window onkeydown={focusFindField} />

<nav aria-label="Left dock">
  <div class="brand">
    <Logo /><b>jdesk</b>
    <Button isSquare aria-label="New chat" onclick={() => goto(resolve("/new"))}><Icon name="plus" /></Button>
  </div>
  <div class="banner"><ConnectionBanner /></div>
  <label>
    <Icon name="search" />
    <input type="search" placeholder="Find" aria-label="Find" bind:this={findField} bind:value={chatList.searchText} />
    <kbd>Ctrl K</kbd>
  </label>
  <a href={resolve("/")} aria-current={page.route.id === "/" ? "page" : undefined}>
    <Icon name="desk" />Desk
    {#if waitingCount > 0}<Badge needsAnswer>{waitingCount}</Badge>{/if}
  </a>
  {#each docks.left.panels as Panel (Panel)}<Panel />{/each}
  <div class="hills"><Hills /></div>
</nav>

<style>
  nav {
    width: var(--left-dock-width);
    min-height: 0;
    display: flex;
    flex-direction: column;
    border-right: 1px solid var(--border);
    background: var(--background-subtle);

    @media (width < 720px) {
      width: auto;
      border-right: 0;
      background: var(--background);
      overflow: hidden auto;
    }
  }

  .brand {
    flex: none;
    height: 28px;
    margin: 12px 12px 12px 20px;
    display: flex;
    align-items: center;
    gap: 8px;

    & b {
      margin-right: auto;
      font-size: 14px;
      font-weight: 600;
      letter-spacing: -0.012em;
    }

    @media (width < 720px) {
      position: sticky;
      z-index: 1;
      top: 0;
      height: 56px;
      margin: 0;
      padding: 0 16px;
      border-bottom: 1px solid var(--border);
      background: var(--background);

      & b {
        font-size: 16px;
      }
    }
  }

  .banner {
    display: none;

    @media (width < 720px) {
      display: block;
    }
  }

  label {
    flex: none;
    height: 32px;
    margin: 0 12px 8px;
    padding: 0 8px;
    border: 1px solid var(--border);
    border-radius: var(--radius-small);
    background: var(--background);
    display: flex;
    align-items: center;
    gap: 8px;
    color: var(--text-tertiary);
    font-size: 13px;

    &:focus-within {
      border-color: var(--text-tertiary);
    }

    @media (width < 720px) {
      height: 44px;
      margin: 12px 16px 4px;
      padding: 0 12px;
      border-radius: var(--radius-medium);
      font-size: 16px;
    }
  }

  input {
    flex: 1;
    min-width: 0;
    border: 0;
    outline: 0;
    background: none;
    color: var(--text);

    &::placeholder {
      color: var(--text-tertiary);
    }
  }

  kbd {
    padding: 0 4px;
    border: 1px solid var(--border);
    border-radius: 4px;
    font: 500 11px/16px var(--mono);
    letter-spacing: 0;
    white-space: nowrap;

    @media (width < 720px) {
      display: none;
    }
  }

  a {
    flex: none;
    height: 32px;
    margin: 0 12px 8px;
    padding: 0 8px;
    border-radius: var(--radius-small);
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 13.5px;
    font-weight: 500;
    text-decoration: none;

    & > :global(svg) {
      color: var(--text-tertiary);
    }

    & > :global(.badge) {
      margin-left: auto;
    }

    &:hover,
    &[aria-current="page"] {
      background: var(--fill);
    }

    @media (width < 720px) {
      height: 44px;
      margin: 0 8px;
      font-size: 15px;

      &[aria-current="page"] {
        background: none;
      }
    }
  }

  .hills {
    flex: 1 1 0;
    min-height: 0;
    display: flex;
    flex-direction: column;

    @media (width < 720px) {
      display: none;
    }
  }
</style>
