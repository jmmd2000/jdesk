<script lang="ts">
  import type { Snippet } from "svelte";
  import { resolve } from "$app/paths";
  import { chatPlace, chatTitle } from "$lib/chats/labels";
  import { formatWhen } from "$lib/chats/times";
  import { clock } from "$lib/clock.svelte";
  import AgentStack from "$lib/components/AgentStack.svelte";
  import AskFrame from "$lib/components/AskFrame.svelte";
  import { helper } from "$lib/helper.svelte";
  import type { Agent, ChatRow } from "$lib/messages/rows";

  interface Props {
    chat: ChatRow;
    /** The agent that asks. The chat can be with another one by now. */
    agent: Agent | null;
    /** What the agent asks, in a sentence. */
    sentence: string;
    askedAt: number;
    /** On the Desk the card names its chat. In a chat it stands out from the thread. */
    isOnDesk: boolean;
    problem: string | null;
    children: Snippet;
    footer: Snippet;
  }

  let { chat, agent, sentence, askedAt, isOnDesk, problem, children, footer }: Props = $props();
</script>

<AskFrame label={isOnDesk ? chatTitle(chat) : sentence} {agent} isPlain={isOnDesk} {footer}>
  {#snippet header()}
    {#if isOnDesk}
      {#if chat.agents.length > 0}<AgentStack agents={chat.agents} />{/if}
      <a href={resolve("/chat/[id]", { id: chat.id })}>{chatTitle(chat)}</a>
      <span>{chatPlace(chat, helper.rows.findProject(chat.project_id))}</span>
      <time datetime={new Date(askedAt).toISOString()}>{formatWhen(askedAt, clock.minute)}</time>
    {:else}
      <h3>{sentence}</h3>
    {/if}
  {/snippet}
  {#if isOnDesk}<p class="sentence">{sentence}</p>{/if}
  {@render children()}
  {#if problem}<p role="alert">{problem}</p>{/if}
</AskFrame>

<style>
  a,
  span {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  a {
    font-weight: 600;
    text-decoration: none;

    &:hover {
      text-decoration: underline;
      text-underline-offset: 2px;
    }
  }

  span {
    flex: 0 1 auto;
    color: var(--text-tertiary);
  }

  time {
    flex: none;
    margin-left: auto;
    font-size: calc(12px * var(--text-scale));
    font-variant-numeric: tabular-nums;
    color: var(--text-tertiary);

    @media (width < 720px) {
      font-size: calc(13px * var(--text-scale));
    }
  }

  .sentence {
    margin-bottom: 8px;
    font-size: calc(13px * var(--text-scale));
    color: var(--text-secondary);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }

  [role="alert"] {
    margin-top: 8px;
    font-size: calc(13px * var(--text-scale));
    font-weight: 500;
  }
</style>
