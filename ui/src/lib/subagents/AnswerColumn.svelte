<script lang="ts">
  import { resolve } from "$app/paths";
  import Markdown from "$lib/chat/Markdown.svelte";
  import { agentNames } from "$lib/chats/labels";
  import { childStatus, findAnswer } from "$lib/chats/lanes";
  import AgentMark from "$lib/components/AgentMark.svelte";
  import Button from "$lib/components/Button.svelte";
  import { helper } from "$lib/helper.svelte";
  import type { ChildChat } from "$lib/messages/rows";
  import { childModel } from "./childModel";
  import LaneTime from "./LaneTime.svelte";

  let { chat }: { chat: ChildChat } = $props();

  const history = $derived(helper.rows.findHistory(chat.id));
  /** The answer is in the first turn, so it is known only when every page is in. */
  const isWhole = $derived(history?.status === "ready" && history.before === null);
  const answer = $derived(isWhole ? findAnswer(helper.rows.chatRows(chat.id)) : undefined);
  const name = $derived(childModel(chat));

  $effect(() => helper.openChat(chat.id));

  $effect(() => {
    if (history?.status === "ready" && history.before !== null) void helper.loadOlder(chat.id);
  });
</script>

<article aria-label={name}>
  <header>
    {#if chat.agent}<AgentMark agent={chat.agent} />{/if}
    <h2>{name}</h2>
    {#if chat.agent}<span class="agent">{agentNames[chat.agent]}</span>{/if}
    <LaneTime status={childStatus(chat)} />
  </header>
  {#if history?.status === "failed"}
    <p>The chat didn't load</p>
    <Button onclick={() => helper.openChat(chat.id)}>Retry</Button>
  {:else if answer}
    <Markdown text={answer.text} />
  {:else if isWhole}
    <p>{chat.child.ended_at === null ? "No answer yet" : "No answer"}</p>
  {/if}
  <a href={resolve("/chat/[id]", { id: chat.id })}>Open chat</a>
</article>

<style>
  article {
    min-width: 0;
    padding: 16px 24px 24px;
    overflow: hidden auto;
    scroll-snap-align: start;

    & + :global(article) {
      border-left: 1px solid var(--border);
    }

    @media (width < 720px) {
      padding: 12px 16px 24px;
    }
  }

  header {
    margin-bottom: 12px;
    display: flex;
    align-items: baseline;
    gap: 8px;
    font-size: calc(13px * var(--text-scale));
  }

  h2 {
    font-size: inherit;
    font-weight: 600;
    white-space: nowrap;
  }

  .agent {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--text-tertiary);
  }

  p {
    margin-bottom: 8px;
    color: var(--text-tertiary);
  }

  a {
    margin-top: 16px;
    display: inline-block;
    font-size: calc(13px * var(--text-scale));
    color: var(--text-secondary);
    text-underline-offset: 2px;

    &:hover {
      color: var(--text);
    }

    @media (width < 720px) {
      padding: 12px 0;
      margin-top: 4px;
    }
  }
</style>
