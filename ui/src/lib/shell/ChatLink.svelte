<script lang="ts">
  import { resolve } from "$app/paths";
  import { page } from "$app/state";
  import { chatPlace } from "$lib/chats/labels";
  import type { ListEntry } from "$lib/chats/listEntries";
  import { formatWhen } from "$lib/chats/times";
  import { chatMenuItems, sessionMenuItems } from "$lib/archive/chatMenuItems";
  import AgentStack from "$lib/components/AgentStack.svelte";
  import Badge from "$lib/components/Badge.svelte";
  import ContextMenu, { type MenuPlace } from "$lib/components/ContextMenu.svelte";
  import Icon from "$lib/components/Icon.svelte";
  import { helper } from "$lib/helper.svelte";

  interface Props {
    entry: ListEntry;
    now: number;
    /** The second line names the project. */
    hasTwoLines: boolean;
    /** The time stands in place of the state, for a group that says the state already. */
    isStateHidden?: boolean;
  }

  let { entry, now, hasTwoLines, isStateHidden = false }: Props = $props();

  const address = $derived(entry.mark === "unopened" ? resolve("/outside/[id]", { id: entry.id }) : resolve("/chat/[id]", { id: entry.id }));

  /** A session from outside that was not read has no chat yet. */
  const chat = $derived(helper.rows.findChat(entry.id));
  let menuPlace = $state.raw<MenuPlace | null>(null);

  const menuItems = $derived(chat ? chatMenuItems(chat) : sessionMenuItems(entry.id));

  function openMenu(event: MouseEvent): void {
    if (menuItems.length === 0) return;
    event.preventDefault();
    menuPlace = { x: event.clientX, y: event.clientY };
  }
</script>

<!-- eslint-disable-next-line svelte/no-navigation-without-resolve -- the address is resolved above -->
<a oncontextmenu={openMenu} href={address} aria-current={page.params.id === entry.id ? "page" : undefined} class={{ outside: entry.mark !== null, hasTwoLines }}>
  <span class="mark"><AgentStack agents={entry.agents} /></span>
  <span class="title">{entry.title}</span>
  <span class="end">
    {#if entry.mark}<abbr title="Started outside jdesk"><Icon name="outside" size={14} /></abbr>{/if}
    {#if isStateHidden || entry.state === "idle"}
      <time datetime={new Date(entry.lastActivityAt).toISOString()}>{formatWhen(entry.lastActivityAt, now)}</time>
    {:else if entry.state === "approval"}
      <Badge needsAnswer>Approve</Badge>
    {:else if entry.state === "question"}
      <Badge needsAnswer>Answer</Badge>
    {:else}
      <Badge>{entry.state === "stopping" ? "Stopping" : "Working"}</Badge>
    {/if}
  </span>
  {#if hasTwoLines}<small>{chatPlace(entry, helper.rows.findProject(entry.projectID))}</small>{/if}
</a>
{#if menuPlace}<ContextMenu label="Chat" items={menuItems} place={menuPlace} close={() => (menuPlace = null)} />{/if}

<style>
  a {
    height: 32px;
    padding: 0 8px;
    border-radius: var(--radius-small);
    display: grid;
    grid-template-columns: 10px minmax(0, 1fr) auto;
    column-gap: 10px;
    align-items: center;
    font-size: 13.5px;
    text-decoration: none;
    transition: background-color 120ms var(--ease);

    &:hover {
      background: var(--fill);
    }

    &[aria-current="page"] {
      background: var(--fill);
      font-weight: 500;
    }

    &.outside {
      color: var(--text-secondary);

      & .mark {
        color: var(--text-tertiary);
      }
    }

    &.hasTwoLines {
      height: 48px;
      align-content: center;

      &:not(.outside) .title {
        font-weight: 500;
      }
    }

    @media (width < 720px) {
      height: 48px;
      font-size: 15px;

      &.hasTwoLines {
        height: 56px;
      }
    }
  }

  .mark {
    display: grid;
    color: var(--text-secondary);
  }

  .title,
  small {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  small {
    grid-column: 2 / -1;
    font-size: 12.5px;
    font-weight: 400;
    color: var(--text-tertiary);
  }

  .end {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 12px;
    font-weight: 400;
    font-variant-numeric: tabular-nums;
    color: var(--text-tertiary);
  }

  abbr {
    display: grid;
  }

  @media (width < 720px) {
    small,
    .end {
      font-size: 13px;
    }
  }
</style>
