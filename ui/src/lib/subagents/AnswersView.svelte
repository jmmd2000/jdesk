<script lang="ts">
  import { resolve } from "$app/paths";
  import { page } from "$app/state";
  import { groupByPrompt } from "$lib/chats/lanes";
  import Prompt from "$lib/chat/Prompt.svelte";
  import { agentList } from "$lib/composer/agentList.svelte";
  import { helper } from "$lib/helper.svelte";
  import type { ChatRow } from "$lib/messages/rows";
  import AnswerColumn from "./AnswerColumn.svelte";

  /** What the children with the same prompt answered, side by side. A phone shows one at a time, and the next is a swipe away. */
  let { chat }: { chat: ChatRow } = $props();

  const wantedID = $derived(page.url.searchParams.get("child"));
  const children = $derived(groupByPrompt(helper.rows.childChats(chat.id)).find(group => group.some(child => child.id === wantedID)) ?? []);

  $effect(() => {
    if (helper.readyConnection > 0) void agentList.load();
  });
</script>

{#if children.length === 0}
  <p>No answers to compare. <a href={resolve("/chat/[id]", { id: chat.id })}>Back to chat</a></p>
{:else}
  <div class="answers">
    <div class="prompt"><Prompt text={children[0].child.prompt} attachments={[]} /></div>
    <div class="columns">
      {#each children as child (child.id)}<AnswerColumn chat={child} />{/each}
    </div>
  </div>
{/if}

<style>
  .answers {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }

  .prompt {
    flex: none;
    max-height: 30dvh;
    padding: 20px 24px;
    border-bottom: 1px solid var(--border);
    overflow: hidden auto;

    @media (width < 720px) {
      padding: 16px;
    }
  }

  .columns {
    flex: 1;
    min-height: 0;
    display: grid;
    grid-auto-flow: column;
    grid-auto-columns: minmax(320px, 1fr);
    grid-template-rows: minmax(0, 1fr);
    overflow: auto hidden;

    @media (width < 720px) {
      grid-auto-columns: 88%;
      scroll-snap-type: x mandatory;
    }
  }

  p {
    padding: 24px;
    color: var(--text-secondary);
  }
</style>
