<script lang="ts">
  import Button from "$lib/components/Button.svelte";
  import { helper } from "$lib/helper.svelte";
  import ResultLink from "./ResultLink.svelte";
  import type { ResultKind } from "./filters";
  import { kindNames } from "./kindNames";
  import type { ResultSection, Search } from "./search.svelte";

  /** What was found, by kind. With nothing typed it is the recent chats. */
  let { search, showKind }: { search: Search; showKind: (kind: ResultKind) => void } = $props();

  const isAll = $derived(search.shownKind === "all");
  const isRecent = $derived(isAll && search.wantedText === "");
  const hasFailedArtefacts = $derived(helper.rows.galleryStatus === "failed" && !isRecent && (isAll || search.shownKind === "artefacts"));
  const problem = $derived(isRecent || !(isAll || search.shownKind === "messages") ? null : search.problem);

  function isCut(section: ResultSection): boolean {
    return section.total > section.rows.length;
  }
</script>

<!-- The heading and its button stand outside the lists, which hold only what can be chosen. -->
<div id="search-results" class={{ isAll }}>
  {#each search.sections as section (section.kind)}
    {#if section.rows.length > 0}
      {@const name = isRecent ? "Recent" : kindNames[section.kind]}
      <section aria-label={name}>
        {#if isAll}
          <h2>
            {name}
            {#if !isRecent && isCut(section)}<button type="button" aria-label="Show all {name.toLowerCase()}" onclick={() => showKind(section.kind)}>Show all</button>{/if}
          </h2>
        {/if}
        <div role="listbox" aria-label={name}>
          {#each section.rows as row (row.id)}<ResultLink {row} wantedText={search.wantedText} isChosen={row === search.chosen} />{/each}
        </div>
        {#if !isAll && isCut(section)}<div class="more"><Button variant="quiet" onclick={() => search.showMore()}>Show more</Button></div>{/if}
      </section>
    {/if}
  {/each}
  {#if hasFailedArtefacts}
    <p role="alert">The artefacts didn't load. <Button isSmall onclick={() => helper.openGallery()}>Retry</Button></p>
  {/if}
  {#if problem}
    <p role="alert">{problem}</p>
  {:else if search.isLoaded && !search.hasRows && !hasFailedArtefacts}
    <p role="status">No matches</p>
  {/if}
</div>

<style>
  div:not(.isAll) > section {
    padding-top: 12px;
  }

  h2 {
    height: 36px;
    margin-top: 12px;
    padding: 0 12px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    font-size: calc(12.5px * var(--text-scale));
    font-weight: 500;
    color: var(--text-tertiary);

    & button {
      height: 100%;
      color: var(--text-secondary);

      &:hover {
        color: var(--text);
      }
    }

    @media (width < 720px) {
      height: 44px;
      font-size: calc(13px * var(--text-scale));
    }
  }

  .more {
    margin-top: 12px;
  }

  p {
    padding: 32px 12px;
    color: var(--text-secondary);
  }
</style>
