<script lang="ts">
  import { resolve } from "$app/paths";
  import { page } from "$app/state";
  import { chatPlace, chatTitle } from "$lib/chats/labels";
  import { formatWhen } from "$lib/chats/times";
  import AgentMark from "$lib/components/AgentMark.svelte";
  import Badge from "$lib/components/Badge.svelte";
  import { helper } from "$lib/helper.svelte";
  import type { ChatRow } from "$lib/messages/rows";

  /** With two lines, the second names the project, and the state is left to the group. */
  let { chat, now, hasTwoLines }: { chat: ChatRow; now: number; hasTwoLines: boolean } = $props();
</script>

<a href={resolve("/chat/[id]", { id: chat.id })} aria-current={page.params.id === chat.id ? "page" : undefined} class={{ outside: chat.origin === "outside", hasTwoLines }}>
  <span class="mark"
    >{#if chat.agent}<AgentMark agent={chat.agent} />{/if}</span
  >
  <span class="title">{chatTitle(chat)}</span>
  {#if hasTwoLines || chat.state === "idle"}
    <time datetime={new Date(chat.last_activity_at).toISOString()}>{formatWhen(chat.last_activity_at, now)}</time>
  {:else if chat.state === "approval"}
    <Badge needsAnswer>Approve</Badge>
  {:else if chat.state === "question"}
    <Badge needsAnswer>Answer</Badge>
  {:else}
    <Badge>{chat.state === "stopping" ? "Stopping" : "Working"}</Badge>
  {/if}
  {#if hasTwoLines}<small>{chatPlace(chat, helper.rows.findProject(chat.project_id))}</small>{/if}
</a>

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

  time {
    font-size: 12px;
    font-weight: 400;
    font-variant-numeric: tabular-nums;
    color: var(--text-tertiary);
  }

  @media (width < 720px) {
    small,
    time {
      font-size: 13px;
    }
  }
</style>
