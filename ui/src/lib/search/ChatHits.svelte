<script lang="ts">
  import { page } from "$app/state";
  import { showUnseen } from "$lib/chats/approvals";
  import { agentNames, chatTitle } from "$lib/chats/labels";
  import { formatClockTime, formatWhen, isToday } from "$lib/chats/times";
  import { clock } from "$lib/clock.svelte";
  import AgentMark from "$lib/components/AgentMark.svelte";
  import type { SearchHit, SearchResult } from "$lib/messages/replies";
  import type { ChatRow } from "$lib/messages/rows";
  import { messageAddress } from "./messageAddress";

  /** The messages of one chat that hold the text looked for. Each one leads to its place in the chat. */
  let { chat, result }: { chat: ChatRow; result: SearchResult } = $props();

  const count = $derived(result.count > result.hits.length ? `${result.hits.length} of ${result.count}` : null);
  const details = $derived([chat.archived_at === null ? null : "Archived", count].filter(detail => detail !== null).join(" · "));

  /** What a subagent or a chat of its own was asked comes from an agent. */
  function speaker({ role, agent, subagent_id }: SearchHit): string {
    const isAskedByAgent = subagent_id !== null || chat.child !== null;
    const speakers: Record<SearchHit["role"], string> = { user: isAskedByAgent ? "Prompt" : "You", agent: agentNames[agent], thought: "Thinking", handover: "Handover" };
    return speakers[role];
  }

  function when(time: number): string {
    return isToday(time, clock.minute) ? formatClockTime(time) : `${formatWhen(time, clock.minute)} ${formatClockTime(time)}`;
  }
</script>

<article aria-label={chatTitle(chat)}>
  <h3>
    {#if chat.agent}<AgentMark agent={chat.agent} />{/if}
    <span>{chatTitle(chat)}</span>
    {#if details}<small>{details}</small>{/if}
  </h3>
  <ul>
    {#each result.hits as hit (hit.message_id)}
      <li>
        <!-- eslint-disable-next-line svelte/no-navigation-without-resolve -- messageAddress resolves it -->
        <a href={messageAddress(chat.id, hit)} aria-current={page.url.searchParams.get("message") === hit.message_id ? "location" : undefined}>
          <small>{speaker(hit)} · {when(hit.at)}</small>
          <span class="snippet"
            >{#each hit.snippet as piece, index (index)}{#if piece.is_match}<mark>{showUnseen(piece.text)}</mark>{:else}{showUnseen(piece.text)}{/if}{/each}</span
          >
        </a>
      </li>
    {/each}
  </ul>
</article>

<style>
  article + :global(article) {
    margin-top: 4px;
  }

  h3 {
    height: 28px;
    padding: 0 8px;
    display: flex;
    align-items: center;
    gap: 10px;
    font-size: 13.5px;
    font-weight: 500;

    & span {
      flex: 1;
      min-width: 0;
      overflow: hidden;
      text-overflow: ellipsis;
      white-space: nowrap;
    }

    @media (width < 720px) {
      height: 36px;
      font-size: 15px;
    }
  }

  a {
    padding: 4px 8px 6px 28px;
    border-radius: var(--radius-small);
    display: grid;
    text-decoration: none;

    &:hover,
    &[aria-current] {
      background: var(--fill);
    }

    @media (width < 720px) {
      padding-block: 6px 8px;
    }
  }

  small {
    font-size: 12px;
    font-weight: 400;
    font-variant-numeric: tabular-nums;
    color: var(--text-tertiary);
  }

  .snippet {
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 3;
    line-clamp: 3;
    overflow: hidden;
    overflow-wrap: anywhere;
    font-size: 13px;
    color: var(--text-secondary);

    @media (width < 720px) {
      font-size: 14px;
    }
  }

  mark {
    border-radius: 2px;
    background: var(--accent-ring);
    color: var(--text);
  }
</style>
