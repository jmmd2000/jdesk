<script lang="ts">
  import { tick } from "svelte";
  import { replaceState } from "$app/navigation";
  import { resolve } from "$app/paths";
  import { page } from "$app/state";
  import Icon from "$lib/components/Icon.svelte";
  import { helper } from "$lib/helper.svelte";
  import { isShortcut } from "$lib/shortcuts";
  import TopBar from "$lib/shell/TopBar.svelte";
  import SearchBar from "./SearchBar.svelte";
  import SearchResults from "./SearchResults.svelte";
  import { readSearch, searchQuery, type WantedSearch } from "./filters";
  import { Search } from "./search.svelte";

  /** A search starts this long after the last letter. */
  const typingDelay = 150;

  const search = new Search();
  let field: HTMLInputElement;
  let scroller: HTMLElement;
  /** Enter was pressed before the messages for the text were there. */
  let opensWhenSettled = $state(false);

  // A link to the page, and the way back to it, bring the search with them.
  $effect.pre(() => {
    // After the way back, `page.url` is still the address from before `replaceState`.
    void page.url;
    search.change(readSearch(new URLSearchParams(location.search)));
  });

  $effect(() => helper.openGallery());

  $effect(() => {
    if (helper.readyConnection === 0 || !search.needsMessages) return;
    const { wantedText, filters, rowLimit } = search;
    const timer = setTimeout(() => void search.findMessages(wantedText, filters, rowLimit), typingDelay);
    return () => clearTimeout(timer);
  });

  $effect(() => {
    if (!opensWhenSettled || !search.isChosenSettled) return;
    opensWhenSettled = false;
    findChosen()?.click();
  });

  /** The address follows what is typed, without a step in the history for each letter. */
  function change(wanted: Partial<WantedSearch>): void {
    search.change(wanted);
    opensWhenSettled = false;
    scroller.scrollTop = 0;
    // eslint-disable-next-line svelte/no-navigation-without-resolve -- only the query is added to the resolved path
    replaceState(`${resolve("/search")}${searchQuery(search)}`, {});
  }

  function clear(): void {
    change({ text: "" });
    field.focus();
  }

  async function moveChosen(step: 1 | -1): Promise<void> {
    search.moveChosen(step);
    opensWhenSettled = false;
    await tick();
    findChosen()?.scrollIntoView({ block: "nearest" });
  }

  function findChosen(): HTMLElement | null {
    return search.chosen ? document.getElementById(search.chosen.id) : null;
  }

  function handleFieldKey(event: KeyboardEvent): void {
    // These keys also choose and end a word that is put together from several keys, as in Japanese.
    if (event.isComposing || event.altKey) return;
    if (event.key === "ArrowDown") void moveChosen(1);
    else if (event.key === "ArrowUp") void moveChosen(-1);
    else if (event.key === "Escape") clear();
    else if (event.key === "Enter") opensWhenSettled = true;
    else return;
    event.preventDefault();
  }

  /** The left dock opens the page with the same keys. */
  function handleKey(event: KeyboardEvent): void {
    if (isShortcut(event, "search")) field.select();
  }
</script>

<svelte:window onkeydown={handleKey} />

<TopBar title="Search" />
<div class="scroller" bind:this={scroller}>
  <div class="page">
    <div class="top">
      <label>
        <Icon name="search" />
        <!-- The page is opened to type here, or to go on typing. -->
        <!-- svelte-ignore a11y_autofocus -->
        <input
          type="text"
          role="combobox"
          aria-label="Search"
          aria-autocomplete="list"
          aria-expanded={search.hasRows}
          aria-controls="search-results"
          aria-activedescendant={search.chosen?.id}
          autocomplete="off"
          spellcheck="false"
          enterkeyhint="go"
          autofocus
          bind:this={field}
          bind:value={() => search.text, text => change({ text })}
          onkeydown={handleFieldKey}
        />
        {#if search.text !== ""}<button type="button" onclick={clear}>Clear</button>{/if}
      </label>
      <SearchBar {search} {change} />
    </div>
    <SearchResults
      {search}
      showKind={kind => {
        change({ kind });
        field.focus();
      }}
    />
  </div>
</div>

<style>
  .scroller {
    flex: 1;
    min-height: 0;
    overflow: hidden auto;
    /* A chosen row is scrolled clear of the field and the bar. */
    scroll-padding: 170px 0 24px;

    @container (width < 700px) {
      scroll-padding-top: 230px;
    }
  }

  .page {
    max-width: 808px;
    margin-inline: auto;
    padding: 0 24px 48px;

    @media (width < 720px) {
      padding-inline: 16px;
    }
  }

  .top {
    position: sticky;
    z-index: 1;
    top: 0;
    padding-top: 24px;
    border-bottom: 1px solid var(--border);
    background: var(--background);

    @media (width < 720px) {
      padding-top: 16px;
    }
  }

  label {
    height: 44px;
    /* With the border it is as much as in the rows under it. */
    padding: 0 11px;
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-medium);
    display: flex;
    align-items: center;
    gap: 10px;
    font-size: calc(16px * var(--text-scale));
    color: var(--text-tertiary);

    &:focus-within {
      border-color: var(--accent);
      box-shadow: 0 0 0 3px var(--accent-ring);
    }
  }

  input {
    flex: 1;
    align-self: stretch;
    min-width: 0;
    border: 0;
    outline: 0;
    background: none;
    color: var(--text);
  }

  button {
    align-self: stretch;
    margin-right: -6px;
    padding: 0 6px;
    font-size: calc(13px * var(--text-scale));
    color: var(--text-secondary);

    &:hover {
      color: var(--text);
    }
  }
</style>
