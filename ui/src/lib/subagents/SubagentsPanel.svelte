<script lang="ts">
  import { resolve } from "$app/paths";
  import { showUnseen } from "$lib/chats/approvals";
  import { busyFirst, chatLanes, laneStatus, type Lane } from "$lib/chats/lanes";
  import AgentMark from "$lib/components/AgentMark.svelte";
  import Button from "$lib/components/Button.svelte";
  import { helper } from "$lib/helper.svelte";
  import Panel from "$lib/shell/Panel.svelte";
  import { openChat } from "$lib/shell/openChat.svelte";
  import { laneAddress } from "./addresses";
  import { describeLane } from "./describeLane";
  import LaneTime from "./LaneTime.svelte";

  const chat = $derived(openChat.row);
  const chatID = $derived(chat?.id);
  const status = $derived(chatID === undefined ? undefined : helper.rows.findPartStatus("subagents", chatID));

  const cards = $derived.by(() => {
    if (chatID === undefined || status !== "ready") return [];
    const address = (lane: Lane) => (lane.type === "child" ? resolve("/chat/[id]", { id: lane.id }) : laneAddress(chatID, lane.id));
    return busyFirst(chatLanes(helper.rows.chatRows(chatID))).map(lane => ({ id: lane.id, agent: lane.agent, address: address(lane), status: laneStatus(lane), ...describeLane(lane) }));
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
            <LaneTime status={card.status} />
          </header>
          {#if card.model}
            <div class="model">
              {#if card.agent}<AgentMark agent={card.agent} />{/if}{card.model}
            </div>
          {/if}
          {#if card.line}<p class="line">{showUnseen(card.line)}</p>{/if}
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

  b {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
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

  p {
    padding: 4px 8px;
    font-size: 13px;
    color: var(--text-tertiary);
  }

  .cards > p {
    padding-inline: 0;
  }

  .line {
    margin-top: 6px;
    padding: 0;
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    overflow: hidden;
    overflow-wrap: anywhere;
    line-height: 1.45;
    color: var(--text-secondary);
  }

  .retry {
    padding: 4px 8px;
  }
</style>
