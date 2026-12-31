<script lang="ts">
  import { page } from "$app/state";
  import { entryAddress } from "$lib/changes/chatAddresses";
  import { isWaitingForAnswer } from "$lib/chats/groups";
  import { chatPlace } from "$lib/chats/labels";
  import type { ListEntry } from "$lib/chats/listEntries";
  import { formatDuration, formatWhen } from "$lib/chats/times";
  import { clock } from "$lib/clock.svelte";
  import { chatMenuItems, sessionMenuItems } from "$lib/archive/chatMenuItems";
  import AgentStack from "$lib/components/AgentStack.svelte";
  import Badge from "$lib/components/Badge.svelte";
  import ContextMenu, { type MenuPlace } from "$lib/components/ContextMenu.svelte";
  import Icon from "$lib/components/Icon.svelte";
  import { helper } from "$lib/helper.svelte";
  import { finishedTurns } from "./finishedTurns.svelte";

  interface Props {
    entry: ListEntry;
    now: number;
    /** The second line names the project. */
    hasTwoLines: boolean;
    /** Only the time shows, for a group that says the state already. */
    isStateHidden?: boolean;
  }

  let { entry, now, hasTwoLines, isStateHidden = false }: Props = $props();

  /** A session from outside that was not read has no chat yet. */
  const chat = $derived(helper.rows.findChat(entry.id));
  const isCurrent = $derived(page.params.id === entry.id);
  /** The open chat is marked as seen a moment after its turn ends. */
  const isUnread = $derived(entry.isUnread && !isCurrent);
  const needsAnswer = $derived(isWaitingForAnswer(entry));
  const startedAt = $derived(entry.chat?.turn_started_at ?? null);
  /** It can be a subagent's or a child's, so not always the chat's own. */
  const askingAgent = $derived.by(() => {
    const request = needsAnswer ? helper.rows.openRequests(entry.id)[0] : undefined;
    return request ? helper.rows.askingAgent(request.row) : null;
  });
  let menuPlace = $state.raw<MenuPlace | null>(null);

  const menuItems = $derived(chat ? chatMenuItems(chat) : sessionMenuItems(entry.id));

  function openMenu(event: MouseEvent & { currentTarget: Element }): void {
    if (menuItems.length === 0) return;
    event.preventDefault();
    menuPlace = { x: event.clientX, y: event.clientY, owner: event.currentTarget };
  }
</script>

<!-- eslint-disable svelte/no-navigation-without-resolve -- entryAddress resolves it -->
<a
  data-entry={entry.id}
  oncontextmenu={openMenu}
  href={entryAddress(entry)}
  aria-current={isCurrent ? "page" : undefined}
  class={{ outside: entry.mark !== null, hasTwoLines, isUnread, isLit: finishedTurns.isLit(entry.id) }}
  style:--agent-colour={entry.agents.length > 0 ? `var(--agent-${entry.agents[0]})` : null}
>
  <span class="mark"><AgentStack agents={entry.agents} /></span>
  <span class="title"
    >{entry.title}{#if isUnread}<span class="unseen">, not read</span>{/if}</span
  >
  <span class="end">
    {#if entry.mark}<abbr title="Started outside jdesk"><Icon name="outside" size={14} /></abbr>{/if}
    {#if entry.state === "idle" || (isStateHidden && needsAnswer)}
      <time datetime={new Date(entry.lastActivityAt).toISOString()}>{formatWhen(entry.lastActivityAt, now)}</time>
    {:else if entry.state === "approval"}
      <Badge needsAnswer agent={askingAgent}>Approve</Badge>
    {:else if entry.state === "question"}
      <Badge needsAnswer agent={askingAgent}>Answer</Badge>
    {:else}
      <span class="busy">
        {#if entry.state === "stopping"}Stopping{:else if !isStateHidden}Working{/if}
        {#if entry.state === "working" && startedAt !== null}<time>{formatDuration(clock.now - startedAt)}</time>{/if}
      </span>
    {/if}
  </span>
  {#if hasTwoLines}<small>{chatPlace(entry, helper.rows.findProject(entry.projectID))}</small>{/if}
</a>
<!-- eslint-enable svelte/no-navigation-without-resolve -->
{#if menuPlace}<ContextMenu label="Chat" items={menuItems} place={menuPlace} close={() => (menuPlace = null)} />{/if}

<style>
  a {
    position: relative;
    height: calc(32px * var(--text-scale) - var(--row-tightening));
    padding: 0 8px;
    border-radius: var(--radius-small);
    display: grid;
    grid-template-columns: 14px minmax(0, 1fr) auto;
    column-gap: 8px;
    align-items: center;
    font-size: calc(13.5px * var(--text-scale));
    text-decoration: none;
    transition: background-color 120ms var(--ease);

    &:hover {
      background: var(--fill);
    }

    &[aria-current="page"] {
      background: var(--fill);

      & .title {
        font-weight: 500;
        color: var(--text);
      }
    }

    &.isUnread .title {
      font-weight: 650;
      color: var(--text);
    }

    &.isLit {
      @media (prefers-reduced-motion: no-preference) {
        animation: fade 1600ms var(--ease);
      }
    }

    &.outside .mark {
      color: var(--text-tertiary);
    }

    &.hasTwoLines {
      height: calc(48px * var(--text-scale) - var(--row-tightening));
      align-content: center;
    }

    @media (width < 720px) {
      height: calc(48px * var(--text-scale) - var(--row-tightening));
      font-size: calc(15px * var(--text-scale));

      &.hasTwoLines {
        height: calc(56px * var(--text-scale) - var(--row-tightening));
      }
    }
  }

  @keyframes fade {
    from {
      background: color-mix(in oklab, var(--agent-colour, var(--accent)) 42%, transparent);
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

  .title {
    color: var(--text-secondary);
  }

  small {
    grid-column: 2 / -1;
    font-size: calc(12.5px * var(--text-scale));
    font-weight: 400;
    color: var(--text-tertiary);
  }

  .end {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: calc(12px * var(--text-scale));
    font-weight: 400;
    font-variant-numeric: tabular-nums;
    color: var(--text-tertiary);
  }

  .busy {
    white-space: nowrap;
  }

  abbr {
    display: grid;
  }

  @media (width < 720px) {
    small,
    .end {
      font-size: calc(13px * var(--text-scale));
    }
  }
</style>
