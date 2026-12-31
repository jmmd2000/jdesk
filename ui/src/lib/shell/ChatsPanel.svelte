<script lang="ts">
  import { groupChats, type Grouping } from "$lib/chats/groups";
  import { agentNames } from "$lib/chats/labels";
  import { listEntries, matchTitles } from "$lib/chats/listEntries";
  import { clock } from "$lib/clock.svelte";
  import Button from "$lib/components/Button.svelte";
  import Icon from "$lib/components/Icon.svelte";
  import type { MenuItem } from "$lib/components/Menu.svelte";
  import Picker from "$lib/components/Picker.svelte";
  import { describeProblem } from "$lib/data/problems";
  import { helper } from "$lib/helper.svelte";
  import ChatLink from "./ChatLink.svelte";
  import Panel from "./Panel.svelte";
  import { chatList } from "./chatList.svelte";

  const groupingNames: Record<Grouping, string> = { project: "Project", state: "State" };
  const groupings: Grouping[] = ["project", "state"];

  const minute = $derived(clock.minute);
  const groups = $derived.by(() => {
    const rows = helper.rows;
    const entries = matchTitles(listEntries(rows.listChats(), rows.listUnopenedSessions()), chatList.searchText);
    return groupChats(entries, chatList.grouping, projectID => rows.findProject(projectID), minute);
  });
  const foldedCount = $derived(groups.filter(group => chatList.foldedGroups.includes(group.key)).length);

  const menuItems: MenuItem[] = $derived([
    { type: "heading", label: "Group by" },
    ...groupings.map((grouping): MenuItem => ({ type: "choice", label: groupingNames[grouping], isChosen: grouping === chatList.grouping, choose: () => (chatList.grouping = grouping) })),
    { type: "line" },
    { type: "action", label: "Collapse all groups", icon: "collapse", isDisabled: foldedCount === groups.length, run: () => (chatList.foldedGroups = groups.map(group => group.key)) },
    { type: "action", label: "Expand all groups", icon: "expand", isDisabled: foldedCount === 0, run: () => (chatList.foldedGroups = []) },
  ]);

  const names = new Intl.ListFormat("en-IE");
  let isRefreshing = $state(false);
  let refreshProblem = $state<string | null>(null);

  async function refresh(): Promise<void> {
    isRefreshing = true;
    refreshProblem = null;
    try {
      const failed = await helper.actions.refreshOutside();
      if (failed.length > 0) refreshProblem = `No answer from ${names.format(failed.map(agent => agentNames[agent]))}.`;
    } catch (error) {
      refreshProblem = `Not refreshed. ${describeProblem(error)}.`;
    } finally {
      isRefreshing = false;
    }
  }

  function toggleGroup(key: string): void {
    const isFolded = chatList.foldedGroups.includes(key);
    chatList.foldedGroups = isFolded ? chatList.foldedGroups.filter(folded => folded !== key) : [...chatList.foldedGroups, key];
  }
</script>

<Panel panel="chats" canShrink>
  {#snippet controls()}
    <Picker label="Group by {groupingNames[chatList.grouping]}" menuLabel="Chat groups" items={menuItems}>{groupingNames[chatList.grouping]}</Picker>
    <span class="refresh"
      ><Button variant="quiet" isSquare isSmall aria-label="Refresh chats from outside jdesk" title="Refresh chats from outside jdesk" disabled={isRefreshing} onclick={refresh}
        ><Icon name="refresh" /></Button
      ></span
    >
  {/snippet}
  {#if refreshProblem}<p role="alert">{refreshProblem}</p>{/if}

  {#each groups as group (group.key)}
    {@const isFolded = chatList.foldedGroups.includes(group.key)}
    <section aria-label={group.label}>
      <h3>
        <button type="button" aria-expanded={!isFolded} onclick={() => toggleGroup(group.key)}>
          {#if group.needsAnswer}<i></i>{/if}
          <span class="name">{group.label}</span>
          {#if isFolded || group.isCounted}<span class="count">{group.entries.length}</span>{/if}
          <span class={["arrow", { isFolded }]}><Icon name="down" size={14} /></span>
        </button>
      </h3>
      {#if !isFolded}
        <ul>
          {#each group.entries as entry (entry.id)}
            <li><ChatLink {entry} now={minute} hasTwoLines={chatList.grouping === "state"} /></li>
          {/each}
        </ul>
      {/if}
    </section>
  {:else}
    {#if helper.status === "ready"}<p>{chatList.searchText ? "No matches" : "No chats yet"}</p>{/if}
  {/each}
</Panel>

<style>
  section + section {
    margin-top: 8px;
  }

  .refresh {
    margin-left: auto;

    /* The icon ends where the rows do. */
    @media (width < 720px) {
      margin-right: -14px;
    }
  }

  h3 {
    font-size: 12px;
    font-weight: 500;
    color: var(--text-tertiary);

    & button {
      width: 100%;
      height: 28px;
      padding: 0 8px;
      border-radius: var(--radius-small);
      display: flex;
      align-items: center;
      gap: 6px;
      text-align: left;

      &:hover {
        color: var(--text);
      }

      @media (width < 720px) {
        height: 44px;
      }
    }

    @media (width < 720px) {
      font-size: 13px;
    }
  }

  i {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--accent);
  }

  .name {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .count {
    font-variant-numeric: tabular-nums;
  }

  .arrow {
    margin-left: auto;
    display: grid;
    transition: transform 160ms var(--ease);

    &.isFolded {
      transform: rotate(-90deg);
    }
  }

  p {
    padding: 4px 8px;
    font-size: 13px;
    color: var(--text-tertiary);
  }
</style>
