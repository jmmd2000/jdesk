<script lang="ts">
  import { resolve } from "$app/paths";
  import { showUnseen } from "$lib/chats/approvals";
  import { chatTitle } from "$lib/chats/labels";
  import { childStatus, subagentStatus, subagentTitle } from "$lib/chats/lanes";
  import AgentMark from "$lib/components/AgentMark.svelte";
  import Button from "$lib/components/Button.svelte";
  import { helper } from "$lib/helper.svelte";
  import type { Agent } from "$lib/messages/rows";
  import Panel from "$lib/shell/Panel.svelte";
  import { openChat } from "$lib/shell/openChat.svelte";
  import { laneAddress } from "./addresses";
  import { childModel } from "./childModel";
  import LaneTime from "./LaneTime.svelte";

  const chat = $derived(openChat.row);
  const chatID = $derived(chat?.id);
  const status = $derived(chatID === undefined ? undefined : helper.rows.findPartStatus("subagents", chatID));

  const cards = $derived.by(() => {
    if (chatID === undefined || status !== "ready") return [];
    const subagents = helper.rows.chatSubagents(chatID).map(subagent => ({
      ...{ id: subagent.id, address: laneAddress(chatID, subagent.id), title: subagentTitle(subagent), agent: null as Agent | null },
      ...{ detail: subagent.kind, status: subagentStatus(subagent), recent: subagent.recent },
    }));
    const children = helper.rows.childChats(chatID).map(child => ({
      ...{ id: child.id, address: resolve("/chat/[id]", { id: child.id }), title: chatTitle(child), agent: child.agent },
      ...{ detail: childModel(child), status: childStatus(child), recent: child.activity === null ? [] : [child.activity] },
    }));
    return [...subagents, ...children].sort((first, second) => first.status.startedAt - second.status.startedAt);
  });

  $effect(() => {
    if (chatID !== undefined) helper.openSubagents(chatID);
  });
</script>

<Panel panel="subagents" note={cards.length > 0 ? cards.length : undefined}>
  {#if !chat}
    <p>No open chat</p>
  {:else if status === "failed"}
    <p>The subagents didn't load</p>
    <div class="retry"><Button onclick={() => helper.openSubagents(chat.id)}>Retry</Button></div>
  {:else if status === "ready"}
    <div class="cards">
      {#each cards as card (card.id)}
        <!-- eslint-disable-next-line svelte/no-navigation-without-resolve -- the address is resolved where it is made -->
        <a href={card.address}>
          <header>
            <b>{showUnseen(card.title)}</b>
            {#if card.detail && !card.agent}<span class="detail">{card.detail}</span>{/if}
            <LaneTime status={card.status} />
          </header>
          {#if card.agent}<div class="model"><AgentMark agent={card.agent} />{card.detail}</div>{/if}
          {#if card.recent.length > 0}
            <ul>
              {#each card.recent as line, index (index)}<li>{showUnseen(line)}</li>{/each}
            </ul>
          {/if}
        </a>
      {:else}
        <p>No subagents</p>
      {/each}
    </div>
  {/if}
</Panel>

<style>
  .cards {
    padding: 0 8px;
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(100%, 260px), 1fr));
    gap: 8px;
  }

  a {
    min-width: 0;
    padding: 10px 12px 8px;
    border: 1px solid var(--border);
    border-radius: var(--radius-large);
    background: var(--background);
    text-decoration: none;
    transition: border-color 120ms var(--ease);

    &:hover {
      border-color: var(--border-strong);
    }
  }

  header {
    display: flex;
    align-items: baseline;
    gap: 6px;
    font-size: 13px;

    @media (width < 720px) {
      font-size: 14px;
    }
  }

  b,
  .detail,
  li {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  b {
    font-weight: 600;
  }

  .model {
    margin-top: 2px;
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 12px;
    color: var(--text-secondary);

    @media (width < 720px) {
      font-size: 13px;
    }
  }

  /* The detail is cut before the title is. */
  .detail {
    flex: 0 100 auto;
    color: var(--text-tertiary);
  }

  ul {
    margin-top: 4px;
  }

  li {
    font: 400 12px/22px var(--mono);
    letter-spacing: 0;
    color: var(--text-tertiary);

    &:last-child {
      color: var(--text);
    }

    @media (width < 720px) {
      font-size: 13px;
    }
  }

  p {
    padding: 4px 8px;
    font-size: 13px;
    color: var(--text-tertiary);
  }

  .cards > p {
    padding-inline: 0;
  }

  .retry {
    padding: 4px 8px;
  }
</style>
