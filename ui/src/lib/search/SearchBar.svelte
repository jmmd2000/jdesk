<script lang="ts">
  import { agentNames } from "$lib/chats/labels";
  import type { MenuItem } from "$lib/components/Menu.svelte";
  import Picker from "$lib/components/Picker.svelte";
  import { helper } from "$lib/helper.svelte";
  import type { Agent } from "$lib/messages/rows";
  import type { SearchFilters, SearchKind, SearchTime, WantedSearch } from "./filters";
  import { kindNames } from "./kindNames";
  import type { Search } from "./search.svelte";

  /** The kinds with their counts, and the filters. */
  let { search, change }: { search: Search; change: (wanted: Partial<WantedSearch>) => void } = $props();

  const timeNames: Record<SearchTime, string> = { week: "Last week", month: "Last month", year: "Last year" };

  const filters = $derived(search.filters);
  const projects = $derived(helper.rows.listProjects().toSorted((first, second) => first.name.localeCompare(second.name)));
  const projectName = $derived(helper.rows.findProject(filters.projectID)?.name ?? "All projects");
  const agentName = $derived(filters.agent ? agentNames[filters.agent] : "All agents");
  const timeName = $derived(filters.time ? timeNames[filters.time] : "Any time");

  const kinds: SearchKind[] = $derived(search.hasMessages ? ["all", "chats", "messages", "artefacts"] : ["all", "chats", "artefacts"]);

  function count(kind: SearchKind): string | null {
    const total = kind === "all" ? null : search.counts?.[kind];
    return total?.toLocaleString("en-IE") ?? null;
  }

  function filter(changed: Partial<SearchFilters>): void {
    change({ filters: { ...filters, ...changed } });
  }

  const projectItems: MenuItem[] = $derived([
    { type: "choice", label: "All projects", isChosen: filters.projectID === null, choose: () => filter({ projectID: null }) },
    ...projects.map((project): MenuItem => ({ type: "choice", label: project.name, isChosen: project.id === filters.projectID, choose: () => filter({ projectID: project.id }) })),
  ]);

  const agentItems: MenuItem[] = $derived([
    { type: "choice", label: "All agents", isChosen: filters.agent === null, choose: () => filter({ agent: null }) },
    ...(Object.keys(agentNames) as Agent[]).map((agent): MenuItem => ({ type: "choice", label: agentNames[agent], agent, isChosen: agent === filters.agent, choose: () => filter({ agent }) })),
  ]);

  const timeItems: MenuItem[] = $derived([
    { type: "choice", label: "Any time", isChosen: filters.time === null, choose: () => filter({ time: null }) },
    ...(Object.keys(timeNames) as SearchTime[]).map((time): MenuItem => ({ type: "choice", label: timeNames[time], isChosen: time === filters.time, choose: () => filter({ time }) })),
  ]);
</script>

<div class="bar">
  <div class="kinds" role="group" aria-label="Kind">
    {#each kinds as kind (kind)}
      <button type="button" aria-pressed={kind === search.shownKind} onclick={() => change({ kind })}
        >{kindNames[kind]}
        {#if count(kind) !== null}<span>{count(kind)}</span>{/if}</button
      >
    {/each}
  </div>
  <div class="filters">
    <Picker label="Project: {projectName}" menuLabel="Project" items={projectItems} size="medium"><span class="name">{projectName}</span></Picker>
    <Picker label="Agent: {agentName}" menuLabel="Agent" items={agentItems} size="medium">{agentName}</Picker>
    <Picker label="Time: {timeName}" menuLabel="Time" items={timeItems} size="medium" isAtEnd>{timeName}</Picker>
  </div>
</div>

<style>
  .bar {
    padding: 10px 0;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 4px;

    @container (width < 700px) {
      flex-direction: column;
      align-items: stretch;
    }
  }

  .kinds,
  .filters {
    min-width: 0;
    display: flex;
  }

  /* The text of the first kind starts where the field does, and the last filter ends with it. */
  .kinds {
    flex: none;
    margin-left: -10px;
    gap: 4px;

    @media (width < 720px) {
      margin-inline: -8px;
      gap: 0;
    }
  }

  .filters {
    position: relative;
    margin-right: -8px;

    @container (width < 700px) {
      margin-left: -8px;
    }
  }

  button {
    height: 32px;
    padding: 0 10px;
    border-radius: var(--radius-small);
    font-size: 13px;
    font-weight: 500;
    white-space: nowrap;
    color: var(--text-secondary);

    &:hover {
      color: var(--text);
    }

    &[aria-pressed="true"] {
      background: var(--fill);
      color: var(--text);
    }

    & span {
      margin-left: 2px;
      font-weight: 400;
      font-variant-numeric: tabular-nums;
      color: var(--text-tertiary);
    }

    @media (width < 720px) {
      height: 44px;
      padding: 0 8px;
    }
  }

  .name {
    max-width: 120px;
    overflow: hidden;
    text-overflow: ellipsis;
  }
</style>
