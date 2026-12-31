<script lang="ts">
  import { groupChats, listedChats, type Grouping } from "$lib/chats/groups";
  import { clock } from "$lib/clock.svelte";
  import Icon from "$lib/components/Icon.svelte";
  import Menu, { type MenuItem } from "$lib/components/Menu.svelte";
  import { helper } from "$lib/helper.svelte";
  import ChatLink from "./ChatLink.svelte";
  import Panel from "./Panel.svelte";
  import { chatList } from "./chatList.svelte";

  const groupingNames: Record<Grouping, string> = { project: "Project", state: "State" };
  const groupings: Grouping[] = ["project", "state"];

  const minute = $derived(clock.minute);
  const groups = $derived.by(() => {
    const rows = helper.rows;
    const chats = listedChats(rows.listChats(), chatList.searchText);
    return groupChats(chats, chatList.grouping, projectID => rows.findProject(projectID), minute);
  });
  const foldedCount = $derived(groups.filter(group => chatList.foldedGroups.includes(group.key)).length);

  let isMenuOpen = $state(false);
  let menuButton: HTMLButtonElement;

  const menuItems: MenuItem[] = $derived([
    { type: "heading", label: "Group by" },
    ...groupings.map((grouping): MenuItem => ({ type: "choice", label: groupingNames[grouping], isChosen: grouping === chatList.grouping, choose: () => (chatList.grouping = grouping) })),
    { type: "line" },
    { type: "action", label: "Collapse all groups", icon: "collapse", isDisabled: foldedCount === groups.length, run: () => (chatList.foldedGroups = groups.map(group => group.key)) },
    { type: "action", label: "Expand all groups", icon: "expand", isDisabled: foldedCount === 0, run: () => (chatList.foldedGroups = []) },
  ]);

  function closeMenu(): void {
    isMenuOpen = false;
    menuButton.focus();
  }

  function closeFromOutside(event: PointerEvent): void {
    const isInside = event.target instanceof Node && menuButton.parentElement?.contains(event.target);
    if (!isInside) isMenuOpen = false;
  }

  function toggleGroup(key: string): void {
    const isFolded = chatList.foldedGroups.includes(key);
    chatList.foldedGroups = isFolded ? chatList.foldedGroups.filter(folded => folded !== key) : [...chatList.foldedGroups, key];
  }
</script>

<svelte:window onpointerdown={closeFromOutside} />

<Panel title="Chats">
  {#snippet controls()}
    <div class="grouping">
      <button type="button" aria-haspopup="menu" aria-expanded={isMenuOpen} aria-label="Group by {groupingNames[chatList.grouping]}" bind:this={menuButton} onclick={() => (isMenuOpen = !isMenuOpen)}>
        {groupingNames[chatList.grouping]}<Icon name="down" size={14} />
      </button>
      {#if isMenuOpen}<Menu label="Chat groups" items={menuItems} close={closeMenu} />{/if}
    </div>
  {/snippet}

  {#each groups as group (group.key)}
    {@const isFolded = chatList.foldedGroups.includes(group.key)}
    <section aria-label={group.label}>
      <h3>
        <button type="button" aria-expanded={!isFolded} onclick={() => toggleGroup(group.key)}>
          {#if group.needsAnswer}<i></i>{/if}
          <span class="name">{group.label}</span>
          {#if isFolded || group.isCounted}<span class="count">{group.chats.length}</span>{/if}
          <span class={["arrow", { isFolded }]}><Icon name="down" size={14} /></span>
        </button>
      </h3>
      {#if !isFolded}
        <ul>
          {#each group.chats as chat (chat.id)}
            <li><ChatLink {chat} now={minute} hasTwoLines={chatList.grouping === "state"} /></li>
          {/each}
        </ul>
      {/if}
    </section>
  {:else}
    {#if helper.status === "ready"}<p>{chatList.searchText ? "No matches" : "No chats yet"}</p>{/if}
  {/each}
</Panel>

<style>
  .grouping {
    position: relative;

    & > button {
      height: 24px;
      padding: 0 4px 0 6px;
      border-radius: var(--radius-tiny);
      display: flex;
      align-items: center;
      gap: 4px;
      font-size: 12px;
      font-weight: 500;
      transition: background-color 120ms var(--ease);

      & :global(svg) {
        color: var(--text-tertiary);
      }

      &:hover,
      &[aria-expanded="true"] {
        background: var(--fill);
      }

      @media (width < 720px) {
        height: 44px;
        padding: 0 8px;
        font-size: 13px;
      }
    }
  }

  section + section {
    margin-top: 8px;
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
