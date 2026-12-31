<script lang="ts">
  import { resolve } from "$app/paths";
  import { listEntries } from "$lib/chats/listEntries";
  import { formatDuration, formatWhen } from "$lib/chats/times";
  import { describeActivity } from "$lib/chats/waiting";
  import { clock } from "$lib/clock.svelte";
  import AgentStack from "$lib/components/AgentStack.svelte";
  import Icon from "$lib/components/Icon.svelte";
  import { helper } from "$lib/helper.svelte";

  const entries = $derived(listEntries(helper.rows.listChats(), helper.rows.listUnopenedSessions()));
</script>

<table>
  <thead>
    <tr><th class="chat">Chat</th><th class="project">Project</th><th class="now">Now</th><th class="last">Last</th></tr>
  </thead>
  <tbody>
    {#each entries as { id, title, agents, projectID, mark, isUnread, state, lastActivityAt, chat } (id)}
      {@const activity = chat ? describeActivity(chat, helper.rows.openRequests(id)[0]) : { state: null, detail: "" }}
      <tr class={{ isUnread }}>
        <td class="chat">
          <span class="name">
            {#if agents.length > 0}<AgentStack {agents} />{/if}
            <a href={chat ? resolve("/chat/[id]", { id }) : resolve("/outside/[id]", { id })}
              >{title}{#if isUnread}<span class="unseen">, not read</span>{/if}</a
            >
            {#if mark}<abbr title="Started outside jdesk"><Icon name="outside" size={14} /></abbr>{/if}
          </span>
        </td>
        <td class="project">{helper.rows.findProject(projectID)?.name ?? "Unfiled"}</td>
        <td class="now">
          {#if activity.state}<b>{activity.state}</b>{/if}
          {activity.detail}
        </td>
        <td class="last">
          {#if state === "working" && chat && chat.turn_started_at !== null}
            {formatDuration(clock.now - chat.turn_started_at)}
          {:else}
            <time datetime={new Date(lastActivityAt).toISOString()}>{formatWhen(lastActivityAt, clock.minute)}</time>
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
    overflow: hidden;
    font-size: calc(13.5px * var(--text-scale));
    text-align: left;
  }

  th {
    height: 32px;
    background: var(--background-subtle);
    font-size: calc(12px * var(--text-scale));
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
    height: calc(40px * var(--text-scale) - var(--row-tightening));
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

  /* These two share what the others leave, and are cut off when it is too little. */
  .chat,
  .now {
    width: 50%;
    max-width: 0;
  }

  .project,
  .last {
    padding-inline: 16px;
  }

  .last {
    text-align: right;
  }

  td.last {
    font-size: calc(12.5px * var(--text-scale));
    font-variant-numeric: tabular-nums;
    color: var(--text-tertiary);
  }

  .name {
    display: flex;
    align-items: center;
    gap: 10px;
  }

  abbr {
    display: grid;
    color: var(--text-tertiary);
  }

  a {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    color: var(--text-secondary);
    text-decoration: none;

    /* The whole row opens the chat. */
    &::after {
      content: "";
      position: absolute;
      inset: 0;
    }

    .isUnread & {
      font-weight: 650;
      color: var(--text);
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
      height: calc(60px * var(--text-scale) - var(--row-tightening));
      padding: 0 14px;
      border-bottom: 1px solid var(--border);
      display: grid;
      grid-template: "chat last" auto "now now" auto / minmax(0, 1fr) auto;
      align-content: center;
      column-gap: 12px;
      font-size: calc(15px * var(--text-scale));

      &:last-child {
        border-bottom: 0;
      }
    }

    td,
    td:first-child,
    td:last-child {
      width: auto;
      max-width: none;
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
      font-size: calc(13px * var(--text-scale));

      &:empty {
        display: none;
      }
    }

    td.last {
      grid-area: last;
      font-size: calc(13px * var(--text-scale));
    }
  }
</style>
