<script lang="ts">
  import { tick } from "svelte";
  import { afterNavigate, goto } from "$app/navigation";
  import { resolve } from "$app/paths";
  import { page } from "$app/state";
  import { waitingChats } from "$lib/chats/waiting";
  import Badge from "$lib/components/Badge.svelte";
  import Button from "$lib/components/Button.svelte";
  import Icon from "$lib/components/Icon.svelte";
  import Logo from "$lib/components/Logo.svelte";
  import { helper } from "$lib/helper.svelte";
  import { screen } from "$lib/screen.svelte";
  import SearchResults from "$lib/search/SearchResults.svelte";
  import { searchQuery } from "$lib/search/filters";
  import { search } from "$lib/search/search.svelte";
  import ConnectionBanner from "./ConnectionBanner.svelte";
  import DockPanels from "./DockPanels.svelte";
  import PanelView from "./PanelView.svelte";
  import { setDockOpen } from "./layout";
  import { panelDrag } from "./panelDrag.svelte";
  import { panelLayout } from "./panelLayout.svelte";

  const waitingCount = $derived(waitingChats(helper.rows.listChats()).length);

  let findField: HTMLInputElement;

  const isSearching = $derived(search.text.trim() !== "");

  function handleKey(event: KeyboardEvent): void {
    if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "k") {
      event.preventDefault();
      void openFind();
    } else if (isSearching && (event.key === "ArrowDown" || event.key === "ArrowUp")) {
      moveFocus(event, event.key === "ArrowDown" ? 1 : -1);
    }
  }

  async function openFind(): Promise<void> {
    panelLayout.change(layout => setDockOpen(layout, "left", true));
    await tick();
    findField.select();
  }

  /** Goes on in the search page with the text that was typed. */
  function openSearchPage(): void {
    // eslint-disable-next-line svelte/no-navigation-without-resolve -- only the query is added to the resolved path
    void goto(`${resolve("/search")}${searchQuery(search.text)}`);
  }

  // The search page has the text now.
  afterNavigate(({ to }) => {
    if (to?.route.id === "/search") search.text = "";
  });

  function handleFindKey(event: KeyboardEvent): void {
    // Enter also ends a word that is put together from several keys, as in Japanese.
    if (event.key !== "Enter" || event.isComposing || !helper.offers("search")) return;
    event.preventDefault();
    openSearchPage();
  }

  function clearSearch(): void {
    search.text = "";
    findField.focus();
  }

  /** Moves between the field and the results. */
  function moveFocus(event: KeyboardEvent, step: 1 | -1): void {
    const stops = [findField, ...document.querySelectorAll<HTMLElement>("nav [data-results] a")];
    const current = stops.findIndex(stop => stop === document.activeElement);
    if (current === -1) return;
    event.preventDefault();
    stops[Math.min(Math.max(current + step, 0), stops.length - 1)].focus();
  }
</script>

<svelte:window onkeydown={handleKey} />

<nav aria-label="Left dock" class={{ isTarget: panelDrag.lifted }} data-dock="left">
  <div class="brand">
    <Logo /><b>jdesk</b>
    <Button isSquare aria-label="New chat" onclick={() => goto(resolve("/new"))}><Icon name="plus" /></Button>
  </div>
  <div class="banner"><ConnectionBanner /></div>
  <label>
    <Icon name="search" />
    <input type="search" placeholder="Find" aria-label="Find" bind:this={findField} bind:value={search.text} onkeydown={handleFindKey} />
    {#if search.text === ""}<kbd>Ctrl K</kbd>{:else}<button type="button" aria-label="Clear" onclick={clearSearch}><Icon name="close" /></button>{/if}
  </label>
  {#if isSearching}
    <div class="results">
      {#if helper.offers("search")}
        <!-- eslint-disable-next-line svelte/no-navigation-without-resolve -- only the query is added to the resolved path -->
        <a href="{resolve('/search')}{searchQuery(search.text)}"><Icon name="search" />Open in search</a>
      {/if}
      <SearchResults {search} />
    </div>
  {:else}
    <a href={resolve("/desk")} aria-current={page.route.id === "/desk" || page.route.id === "/" ? "page" : undefined}>
      <Icon name="desk" />Desk
      {#if waitingCount > 0}<Badge needsAnswer>{waitingCount}</Badge>{/if}
    </a>
    <a href={resolve("/artefacts")} aria-current={page.route.id === "/artefacts" ? "page" : undefined}><Icon name="picture" />Artefacts</a>
    {#if helper.offers("archive")}
      <a href={resolve("/archive")} aria-current={page.route.id === "/archive" ? "page" : undefined}><Icon name="archive" />Archive</a>
    {/if}
    {#if helper.offers("setUp")}
      <a href={resolve("/set-up")} aria-current={page.route.id === "/set-up" ? "page" : undefined}><Icon name="list" />Set-up</a>
    {/if}
    {#if helper.offers("settings")}
      <a href={resolve("/settings")} aria-current={page.route.id === "/settings" ? "page" : undefined}><Icon name="sliders" />Settings</a>
    {/if}
    {#if screen.isPhone}
      <PanelView panel="chats" />
    {:else if panelLayout.isLoaded}
      <DockPanels side="left" />
    {/if}
  {/if}
</nav>

<style>
  nav {
    width: var(--left-dock-width);
    min-height: 0;
    display: flex;
    flex-direction: column;
    border-right: 1px solid var(--border);
    background: var(--background-subtle);
    overflow: hidden auto;
    transition: background-color 160ms var(--ease);

    &.isTarget {
      background: color-mix(in oklch, var(--accent) 5%, var(--background-subtle));
    }

    @media (width < 720px) {
      width: auto;
      border-right: 0;
      background: var(--background);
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

    /* The button beside the field does this. */
    &::-webkit-search-cancel-button {
      display: none;
    }
  }

  label button {
    flex: none;
    width: 24px;
    height: 24px;
    margin-right: -4px;
    border-radius: var(--radius-tiny);
    display: grid;
    place-items: center;

    &:hover {
      color: var(--text);
    }

    @media (width < 720px) {
      width: 44px;
      height: 44px;
      margin-right: -12px;
    }
  }

  .results {
    flex: 0 1 auto;
    min-height: 160px;
    padding: 0 12px 12px;
    overflow: hidden auto;

    & > a {
      margin-inline: 0;
      margin-bottom: 0;
    }

    @media (width < 720px) {
      padding: 0 8px 12px;
      overflow: visible;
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

    &:has(+ a) {
      margin-bottom: 2px;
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
</style>
