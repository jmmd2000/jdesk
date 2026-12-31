<script lang="ts">
  import { resolve } from "$app/paths";
  import { listedChats } from "$lib/chats/groups";
  import { chatTitle } from "$lib/chats/labels";
  import { formatDuration, formatWhen } from "$lib/chats/times";
  import { describeActivity } from "$lib/chats/waiting";
  import { clock } from "$lib/clock.svelte";
  import AgentMark from "$lib/components/AgentMark.svelte";
  import { helper } from "$lib/helper.svelte";

  const chats = $derived(listedChats(helper.rows.listChats(), ""));
</script>

<table>
  <thead>
    <tr><th class="chat">Chat</th><th class="project">Project</th><th class="now">Now</th><th class="last">Last</th></tr>
  </thead>
  <tbody>
    {#each chats as chat (chat.id)}
      {@const activity = describeActivity(chat, helper.rows.openRequests(chat.id)[0])}
      <tr class={{ outside: chat.origin === "outside" }}>
        <td class="chat">
          <span class="name">
            {#if chat.agent}<AgentMark agent={chat.agent} />{/if}
            <a href={resolve("/chat/[id]", { id: chat.id })}>{chatTitle(chat)}</a>
          </span>
        </td>
        <td class="project">{helper.rows.findProject(chat.project_id)?.name ?? "Unfiled"}</td>
        <td class="now">
          {#if activity.state}<b>{activity.state}</b>{/if}
          {activity.detail}
        </td>
        <td class="last">
          {#if chat.state === "working" && chat.turn_started_at !== null}
            {formatDuration(clock.now - chat.turn_started_at)}
          {:else}
            <time datetime={new Date(chat.last_activity_at).toISOString()}>{formatWhen(chat.last_activity_at, clock.minute)}</time>
          {/if}
        </td>
      </tr>
    {/each}
  </tbody>
</table>

<style>
  table {
    width: 100%;
    border: 1px solid var(--border);
    border-radius: var(--radius-large);
    border-spacing: 0;
    background: var(--background);
    table-layout: fixed;
    overflow: hidden;
    font-size: 13.5px;
    text-align: left;
  }

  th {
    height: 32px;
    background: var(--background-subtle);
    font-size: 12px;
    font-weight: 500;
    color: var(--text-tertiary);
  }

  th,
  td {
    padding: 0 8px;
    border-bottom: 1px solid var(--border);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;

    &:first-child {
      padding-left: 14px;
    }

    &:last-child {
      padding-right: 14px;
    }
  }

  td {
    height: 40px;
    color: var(--text-secondary);
  }

  tbody tr {
    position: relative;
    transition: background-color 120ms var(--ease);

    &:hover {
      background: var(--background-subtle);
    }

    &:last-child td {
      border-bottom: 0;
    }
  }

  .chat {
    width: 34%;
  }

  .project {
    width: 112px;
  }

  .last {
    width: 88px;
    text-align: right;
  }

  td.last {
    font-size: 12.5px;
    font-variant-numeric: tabular-nums;
    color: var(--text-tertiary);
  }

  .name {
    display: flex;
    align-items: center;
    gap: 10px;
  }

  a {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    font-weight: 500;
    color: var(--text);
    text-decoration: none;

    /* The whole row opens the chat. */
    &::after {
      content: "";
      position: absolute;
      inset: 0;
    }

    .outside & {
      font-weight: 400;
      color: var(--text-secondary);
    }

    &:focus-visible {
      outline: none;

      &::after {
        outline: 2px solid var(--accent);
        outline-offset: -2px;
        border-radius: var(--radius-small);
      }
    }
  }

  b {
    font-weight: 500;
    color: var(--text);
  }

  /* Each row becomes two lines: the chat and its time, then what it is doing. */
  @media (width < 720px) {
    table,
    tbody {
      display: block;
    }

    thead,
    .project {
      display: none;
    }

    tbody tr {
      height: 60px;
      padding: 0 14px;
      border-bottom: 1px solid var(--border);
      display: grid;
      grid-template: "chat last" auto "now now" auto / minmax(0, 1fr) auto;
      align-content: center;
      column-gap: 12px;
      font-size: 15px;

      &:last-child {
        border-bottom: 0;
      }
    }

    td,
    td:first-child,
    td:last-child {
      width: auto;
      height: auto;
      padding: 0;
      border: 0;
    }

    .chat {
      grid-area: chat;
    }

    .now {
      grid-area: now;
      padding-left: 20px;
      font-size: 13px;

      &:empty {
        display: none;
      }
    }

    td.last {
      grid-area: last;
      font-size: 13px;
    }
  }
</style>
