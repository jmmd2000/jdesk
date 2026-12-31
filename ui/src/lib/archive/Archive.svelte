<script lang="ts">
  import { resolve } from "$app/paths";
  import { chatPlace, chatTitle } from "$lib/chats/labels";
  import { archivedChats } from "$lib/chats/listEntries";
  import { formatWhen } from "$lib/chats/times";
  import { clock } from "$lib/clock.svelte";
  import AgentStack from "$lib/components/AgentStack.svelte";
  import Button from "$lib/components/Button.svelte";
  import { helper } from "$lib/helper.svelte";
  import EmptyMain from "$lib/shell/EmptyMain.svelte";
  import TopBar from "$lib/shell/TopBar.svelte";
  import { chatFiling } from "./chatFiling.svelte";
  import FilingProblem from "./FilingProblem.svelte";

  const chats = $derived(archivedChats(helper.rows.listChats()));
</script>

<TopBar title="Archive" />
<FilingProblem />
<EmptyMain>
  <div class="board">
    {#if chats.length > 0}
      <ul>
        {#each chats as { chat, archivedAt } (chat.id)}
          <li>
            <span class="mark"><AgentStack agents={chat.agents} /></span>
            <span class="names">
              <a href={resolve("/chat/[id]", { id: chat.id })}>{chatTitle(chat)}</a>
              <small>{chatPlace(chat, helper.rows.findProject(chat.project_id))} · Archived {formatWhen(archivedAt, clock.minute)}</small>
            </span>
            <Button isSmall aria-label="Restore {chatTitle(chat)}" onclick={() => chatFiling.setArchived(chat.id, false)}>Restore</Button>
            <Button isSmall aria-label="Delete {chatTitle(chat)}" onclick={() => chatFiling.askToDelete(chat)}>Delete</Button>
          </li>
        {/each}
      </ul>
    {:else if helper.status === "ready"}
      <p>No archived chats</p>
    {/if}
  </div>
</EmptyMain>

<style>
  .board {
    padding: 24px;
    /* The clouds show under the board and not behind its text. */
    background: var(--background);

    @media (width < 720px) {
      padding: 16px;
    }
  }

  ul {
    border: 1px solid var(--border);
    border-radius: var(--radius-large);
  }

  li {
    min-height: calc(56px * var(--text-scale) - var(--row-tightening));
    padding: 8px 14px;
    display: flex;
    align-items: center;
    gap: 8px;

    & + li {
      border-top: 1px solid var(--border);
    }
  }

  .mark {
    display: grid;
    color: var(--text-secondary);
  }

  .names {
    flex: 1;
    min-width: 0;
    margin-left: 2px;
    display: grid;
  }

  a,
  small {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  a {
    font-size: calc(13.5px * var(--text-scale));
    font-weight: 500;
    text-decoration: none;

    &:hover {
      text-decoration: underline;
      text-underline-offset: 2px;
    }

    @media (width < 720px) {
      font-size: calc(15px * var(--text-scale));
    }
  }

  small {
    font-size: calc(12.5px * var(--text-scale));
    color: var(--text-tertiary);
  }

  p {
    color: var(--text-tertiary);
  }
</style>
