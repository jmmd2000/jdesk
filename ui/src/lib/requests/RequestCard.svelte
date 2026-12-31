<script lang="ts">
  import type { Snippet } from "svelte";
  import { resolve } from "$app/paths";
  import { chatPlace, chatTitle } from "$lib/chats/labels";
  import { formatWhen } from "$lib/chats/times";
  import { clock } from "$lib/clock.svelte";
  import AgentMark from "$lib/components/AgentMark.svelte";
  import { helper } from "$lib/helper.svelte";
  import type { ChatRow } from "$lib/messages/rows";

  interface Props {
    chat: ChatRow;
    /** What the agent asks, in a sentence. */
    sentence: string;
    askedAt: number;
    /** On the Desk the card names its chat. In a chat it stands out from the thread. */
    isOnDesk: boolean;
    problem: string | null;
    children: Snippet;
    footer: Snippet;
  }

  let { chat, sentence, askedAt, isOnDesk, problem, children, footer }: Props = $props();
</script>

<section class={{ isOnDesk }} aria-label={isOnDesk ? chatTitle(chat) : sentence}>
  {#if isOnDesk}
    <header>
      {#if chat.agent}<AgentMark agent={chat.agent} />{/if}
      <a href={resolve("/chat/[id]", { id: chat.id })}>{chatTitle(chat)}</a>
      <span class="place">{chatPlace(chat, helper.rows.findProject(chat.project_id))}</span>
      <time datetime={new Date(askedAt).toISOString()}>{formatWhen(askedAt, clock.minute)}</time>
    </header>
  {:else}
    <header>
      <i></i>
      <h3>{sentence}</h3>
    </header>
  {/if}
  <div class="body">
    {#if isOnDesk}<p class="sentence">{sentence}</p>{/if}
    {@render children()}
    {#if problem}<p role="alert">{problem}</p>{/if}
  </div>
  <footer>{@render footer()}</footer>
</section>

<style>
  section {
    border: 1px solid var(--accent);
    border-radius: var(--radius-large);
    background: var(--background);
    box-shadow: 0 0 0 3px var(--accent-ring);
    display: flex;
    flex-direction: column;
    overflow: hidden;

    &.isOnDesk {
      border-color: var(--border);
      box-shadow: var(--shadow-small);
    }
  }

  header {
    padding: 12px 14px 0;
    display: flex;
    align-items: baseline;
    gap: 8px;
    font-size: 13.5px;

    @media (width < 720px) {
      font-size: 14px;
    }
  }

  i {
    flex: none;
    align-self: center;
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--accent);
  }

  h3 {
    min-width: 0;
    font-size: inherit;
    font-weight: 600;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }

  a,
  .place {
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

  .place {
    flex: 0 1 auto;
    color: var(--text-tertiary);
  }

  time {
    flex: none;
    margin-left: auto;
    font-size: 12px;
    font-variant-numeric: tabular-nums;
    color: var(--text-tertiary);

    @media (width < 720px) {
      font-size: 13px;
    }
  }

  .body {
    padding: 8px 14px 12px;
  }

  .sentence {
    margin-bottom: 8px;
    font-size: 13px;
    color: var(--text-secondary);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }

  [role="alert"] {
    margin-top: 8px;
    font-size: 13px;
    font-weight: 500;
  }

  footer {
    margin-top: auto;
    padding: 10px 14px;
    border-top: 1px solid var(--border);
    background: var(--background-subtle);
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: 8px;
  }
</style>
