<script lang="ts">
  import { tick } from "svelte";
  import { groupings, moveGroup, type ChatGroup, type Grouping } from "$lib/chats/groups";
  import { agentNames } from "$lib/chats/labels";
  import { clock } from "$lib/clock.svelte";
  import Button from "$lib/components/Button.svelte";
  import ContextMenu, { type MenuPlace } from "$lib/components/ContextMenu.svelte";
  import Icon from "$lib/components/Icon.svelte";
  import type { MenuItem } from "$lib/components/Menu.svelte";
  import Picker from "$lib/components/Picker.svelte";
  import { describeProblem } from "$lib/data/problems";
  import { helper } from "$lib/helper.svelte";
  import ChatLink from "./ChatLink.svelte";
  import Panel from "./Panel.svelte";
  import { chatGroups, chatList, chooseGrouping } from "./chatList.svelte";
  import { groupDrag } from "./groupDrag.svelte";
  import { panelLayout } from "./panelLayout.svelte";

  const groupingNames: Record<Grouping, string> = { project: "Project", agent: "Agent", state: "State", recent: "Recent" };

  const minute = $derived(clock.minute);
  const groups = $derived(chatGroups());
  const foldedCount = $derived(groups.filter(group => chatList.foldedGroups.includes(group.key)).length);

  /** One list has no header to fold it with. */
  const hasGroups = $derived(chatList.grouping !== "recent");

  const foldItems: MenuItem[] = $derived([
    { type: "line" },
    { type: "action", label: "Collapse all groups", icon: "collapse", isDisabled: foldedCount === groups.length, run: () => (chatList.foldedGroups = groups.map(group => group.key)) },
    { type: "action", label: "Expand all groups", icon: "expand", isDisabled: foldedCount === 0, run: () => (chatList.foldedGroups = []) },
  ]);

  const menuItems: MenuItem[] = $derived([
    ...groupings.map((grouping): MenuItem => ({ type: "choice", label: groupingNames[grouping], isChosen: grouping === chatList.grouping, choose: () => chooseGrouping(grouping) })),
    ...(hasGroups ? foldItems : []),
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

  /** The agents and the states have a fixed order. */
  const canMove = $derived(chatList.grouping === "project" && groups.length > 1);
  let menu = $state.raw<{ group: ChatGroup; place: MenuPlace } | null>(null);

  const moveItems = (key: string): MenuItem[] => {
    const index = groups.findIndex(group => group.key === key);
    return [
      { type: "action", label: "Move up", icon: "up", isDisabled: index === 0, run: () => void move(key, groups[index - 1].key) },
      { type: "action", label: "Move down", icon: "arrowDown", isDisabled: index === groups.length - 1, run: () => void move(key, groups[index + 2]?.key ?? null) },
    ];
  };

  function openMenu(event: MouseEvent & { currentTarget: Element }, group: ChatGroup): void {
    if (!canMove) return;
    event.preventDefault();
    menu = { group, place: { x: event.clientX, y: event.clientY, owner: event.currentTarget } };
  }

  function closeMenu(): void {
    if (menu) focusHeader(menu.group.key);
    menu = null;
  }

  function focusHeader(key: string): void {
    document.querySelector<HTMLElement>(`[data-group="${CSS.escape(key)}"] h3 button`)?.focus();
  }

  /** The browser takes focus from an element that is put in another place. */
  async function move(key: string, before: string | null): Promise<void> {
    const shown = groups.map(group => group.key);
    panelLayout.change(layout => ({ ...layout, projects: moveGroup(layout.projects, shown, key, before) }));
    await tick();
    focusHeader(key);
  }

  function toggleGroup(key: string): void {
    const isFolded = chatList.foldedGroups.includes(key);
    chatList.foldedGroups = isFolded ? chatList.foldedGroups.filter(folded => folded !== key) : [...chatList.foldedGroups, key];
  }
</script>

<Panel panel="chats" canShrink>
  {#snippet controls()}
    {#if helper.offers("outside")}
      <span class="refresh"
        ><Button variant="quiet" isSquare isSmall aria-label="Refresh chats from outside jdesk" title="Refresh chats from outside jdesk" disabled={isRefreshing} onclick={refresh}
          ><Icon name="refresh" /></Button
        ></span
      >
    {/if}
  {/snippet}
  {#if refreshProblem}<p role="alert">{refreshProblem}</p>{/if}

  <div class="grouping">
    <span>Group by</span>
    <Picker label="Group by {groupingNames[chatList.grouping]}" menuLabel="Chat groups" items={menuItems} isAtEnd>{groupingNames[chatList.grouping]}</Picker>
  </div>

  {#each groups as group (group.key)}
    {@const isFolded = chatList.foldedGroups.includes(group.key)}
    <section aria-label={group.label} data-group={group.key} class={{ isLifted: groupDrag.lifted === group.key, isDropPlace: groupDrag.before === group.key }}>
      {#if hasGroups}
        <h3>
          <button
            type="button"
            aria-expanded={!isFolded}
            onclick={() => toggleGroup(group.key)}
            oncontextmenu={event => openMenu(event, group)}
            {@attach canMove ? groupDrag.handle(group.key, before => void move(group.key, before)) : undefined}
          >
            {#if group.needsAnswer}<i></i>{/if}
            <span class="name">{group.label}</span>
            {#if isFolded || group.isCounted}<span class="count">{group.entries.length}</span>{/if}
            <span class={["arrow", { isFolded }]}><Icon name="down" size={14} /></span>
          </button>
        </h3>
      {/if}
      {#if !isFolded}
        <ul>
          {#each group.entries as entry (entry.id)}
            <li><ChatLink {entry} now={minute} hasTwoLines={chatList.grouping !== "project"} isStateHidden={chatList.grouping === "state"} /></li>
          {/each}
        </ul>
      {/if}
    </section>
  {:else}
    {#if helper.status === "ready"}<p>No chats yet</p>{/if}
  {/each}
  {#if groupDrag.before === null}<div class="dropEnd"></div>{/if}
  {#if menu}<ContextMenu label={menu.group.label} items={moveItems(menu.group.key)} place={menu.place} close={closeMenu} />{/if}
</Panel>

<style>
  section {
    position: relative;

    & + section {
      margin-top: 8px;
    }

    &.isLifted {
      opacity: 0.4;
    }
  }

  /* Where the section that is being moved would go. */
  .isDropPlace::before,
  .dropEnd::before {
    content: "";
    position: absolute;
    top: -5px;
    left: 8px;
    right: 8px;
    height: 2px;
    border-radius: 1px;
    background: var(--accent);
  }

  .isDropPlace:first-of-type::before {
    top: -1px;
  }

  .dropEnd {
    position: relative;
  }

  .dropEnd::before {
    top: 2px;
  }

  .grouping {
    margin-bottom: 4px;
    padding: 0 4px 0 8px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    font-size: calc(13px * var(--text-scale));
    color: var(--text-secondary);

    @media (width < 720px) {
      padding-right: 0;
    }
  }

  .refresh {
    margin-left: auto;

    /* The icon ends where the rows do. */
    @media (width < 720px) {
      margin-right: -14px;
    }
  }

  h3 {
    font-size: calc(12px * var(--text-scale));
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
      font-size: calc(13px * var(--text-scale));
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
    font-size: calc(13px * var(--text-scale));
    color: var(--text-tertiary);
  }
</style>
