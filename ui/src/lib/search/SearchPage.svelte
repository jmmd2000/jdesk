<script lang="ts">
  import { replaceState } from "$app/navigation";
  import { resolve } from "$app/paths";
  import { page } from "$app/state";
  import { agentNames } from "$lib/chats/labels";
  import Icon from "$lib/components/Icon.svelte";
  import type { MenuItem } from "$lib/components/Menu.svelte";
  import Picker from "$lib/components/Picker.svelte";
  import { helper } from "$lib/helper.svelte";
  import type { Agent } from "$lib/messages/rows";
  import EmptyMain from "$lib/shell/EmptyMain.svelte";
  import TopBar from "$lib/shell/TopBar.svelte";
  import SearchResults from "./SearchResults.svelte";
  import { readSearch, searchQuery, type SearchFilters } from "./filters";
  import { Search } from "./search.svelte";

  const search = new Search();
  let field: HTMLInputElement;

  const projects = $derived(helper.rows.listProjects().toSorted((first, second) => first.name.localeCompare(second.name)));
  const projectName = $derived(helper.rows.findProject(search.filters.projectID)?.name ?? "All projects");
  const agentName = $derived(search.filters.agent ? agentNames[search.filters.agent] : "All agents");

  // A link to the page, and the way back to it, bring the search with them.
  $effect.pre(() => {
    // After the way back, `page.url` is still the address from before `replaceState`.
    void page.url;
    const { text, filters } = readSearch(new URLSearchParams(location.search));
    search.text = text;
    search.filters = filters;
  });

  /** The address follows what is typed, without a step in the history for each letter. */
  function keepInAddress(): void {
    // eslint-disable-next-line svelte/no-navigation-without-resolve -- only the query is added to the resolved path
    replaceState(`${resolve("/search")}${searchQuery(search.text, search.filters)}`, {});
  }

  function filter(change: Partial<SearchFilters>): void {
    search.filters = { ...search.filters, ...change };
    keepInAddress();
  }

  function clear(): void {
    search.text = "";
    keepInAddress();
    field.focus();
  }

  const projectItems: MenuItem[] = $derived([
    { type: "choice", label: "All projects", isChosen: search.filters.projectID === null, choose: () => filter({ projectID: null }) },
    ...projects.map((project): MenuItem => ({ type: "choice", label: project.name, isChosen: project.id === search.filters.projectID, choose: () => filter({ projectID: project.id }) })),
  ]);

  const agentItems: MenuItem[] = $derived([
    { type: "choice", label: "All agents", isChosen: search.filters.agent === null, choose: () => filter({ agent: null }) },
    ...(Object.keys(agentNames) as Agent[]).map((agent): MenuItem => ({ type: "choice", label: agentNames[agent], agent, isChosen: agent === search.filters.agent, choose: () => filter({ agent }) })),
  ]);
</script>

<TopBar title="Search" />
<EmptyMain>
  <div class="board">
    <label>
      <Icon name="search" />
      <!-- The page is opened to type here, or to go on typing. -->
      <!-- svelte-ignore a11y_autofocus -->
      <input type="search" aria-label="Search" autofocus bind:this={field} bind:value={search.text} oninput={keepInAddress} />
      {#if search.text !== ""}<button type="button" aria-label="Clear" onclick={clear}><Icon name="close" /></button>{/if}
    </label>
    <div class="filters">
      <Picker label="Project: {projectName}" menuLabel="Project" items={projectItems}>{projectName}</Picker>
      <Picker label="Agent: {agentName}" menuLabel="Agent" items={agentItems}>{agentName}</Picker>
    </div>
    {#if search.text.trim() !== ""}<div class="results"><SearchResults {search} /></div>{/if}
  </div>
</EmptyMain>

<style>
  .board {
    width: 100%;
    /* The content is 760 pixels wide at most. */
    padding: 24px max(24px, 100% - 784px) 24px 24px;
    /* The clouds show under the board and not behind its text. */
    background: var(--background);

    @media (width < 720px) {
      padding: 16px;
    }
  }

  label {
    height: 48px;
    padding: 0 14px;
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-large);
    background: var(--background);
    display: flex;
    align-items: center;
    gap: 12px;
    font-size: 17px;
    color: var(--text-tertiary);

    &:focus-within {
      border-color: var(--text-tertiary);
    }
  }

  input {
    flex: 1;
    min-width: 0;
    border: 0;
    outline: 0;
    background: none;
    color: var(--text);

    /* The button beside the field does this. */
    &::-webkit-search-cancel-button {
      display: none;
    }
  }

  label button {
    flex: none;
    width: 28px;
    height: 28px;
    margin-right: -6px;
    border-radius: var(--radius-small);
    display: grid;
    place-items: center;

    &:hover {
      color: var(--text);
    }

    @media (width < 720px) {
      width: 44px;
      height: 44px;
      margin-right: -14px;
    }
  }

  /* The text of the filters and the results starts where the field does. Their hover colour goes past it. */
  .filters {
    margin: 8px -6px;
    display: flex;
    gap: 8px;

    @media (width < 720px) {
      margin: 4px -8px;
    }
  }

  .results {
    margin-inline: -8px;
  }
</style>
