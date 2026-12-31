<script lang="ts">
  import { listEntries, matchTitles } from "$lib/chats/listEntries";
  import { clock } from "$lib/clock.svelte";
  import Button from "$lib/components/Button.svelte";
  import { helper } from "$lib/helper.svelte";
  import ChatLink from "$lib/shell/ChatLink.svelte";
  import ChatHits from "./ChatHits.svelte";
  import { isKept } from "./filters";
  import type { Search } from "./search.svelte";

  /** The chats whose title matches, then the messages that do, by chat. */
  let { search }: { search: Search } = $props();

  /** A search starts this long after the last letter. */
  const typingDelay = 150;
  const firstTitles = 5;

  let hasAllTitles = $state(false);

  /** Whether the text of the messages can be searched too, and not only the titles. */
  const hasMessages = $derived(helper.offers("search"));
  const text = $derived(search.text.trim());
  const titles = $derived(matchTitles(listEntries(helper.rows.listChats(), helper.rows.listUnopenedSessions()), text).filter(entry => isKept(entry, search.filters)));
  const shownTitles = $derived(hasAllTitles ? titles : titles.slice(0, firstTitles));
  const results = $derived(
    (search.found?.results ?? []).flatMap(result => {
      const chat = helper.rows.findChat(result.chat_id);
      return chat ? [{ chat, result }] : [];
    })
  );

  $effect(() => {
    if (helper.status !== "ready" || !hasMessages) return;
    const wanted = text;
    const { filters } = search;
    const timer = setTimeout(() => void search.find(wanted, filters), typingDelay);
    return () => clearTimeout(timer);
  });

  $effect(() => {
    void text;
    hasAllTitles = false;
  });

  // The next search starts with nothing found.
  $effect(() => () => (search.found = null));
</script>

<div data-results>
  {#if titles.length > 0}
    <section aria-label="Chats">
      <h2>Chats</h2>
      <ul>
        {#each shownTitles as entry (entry.id)}<li><ChatLink {entry} now={clock.minute} hasTwoLines isStateHidden /></li>{/each}
      </ul>
      {#if shownTitles.length < titles.length}<Button variant="quiet" isSmall onclick={() => (hasAllTitles = true)}>Show all {titles.length}</Button>{/if}
    </section>
  {/if}
  {#if results.length > 0}
    <section aria-label="Messages">
      <h2>Messages</h2>
      {#each results as { chat, result } (chat.id)}<ChatHits {chat} {result} />{/each}
      {#if search.found?.more}<p>More chats match. Add a word to narrow it.</p>{/if}
    </section>
  {/if}
  {#if search.problem}
    <p role="alert">{search.problem}</p>
  {:else if (search.found || !hasMessages) && titles.length + results.length === 0}
    <p>No matches</p>
  {/if}
</div>

<style>
  section + section {
    margin-top: 8px;
  }

  h2 {
    height: 36px;
    padding: 0 8px;
    display: flex;
    align-items: center;
    font-size: 12px;
    font-weight: 500;
    color: var(--text-secondary);

    @media (width < 720px) {
      height: 44px;
      font-size: 13px;
    }
  }

  p {
    padding: 8px;
    font-size: 13px;
    color: var(--text-tertiary);
  }
</style>
