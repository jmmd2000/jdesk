<script lang="ts">
  import { onMount, tick } from "svelte";
  import { buildThread } from "$lib/chats/thread";
  import { agentNames } from "$lib/chats/labels";
  import Button from "$lib/components/Button.svelte";
  import Notice from "$lib/components/Notice.svelte";
  import { helper } from "$lib/helper.svelte";
  import type { ChatRow } from "$lib/messages/rows";
  import Thread from "./Thread.svelte";

  /** The next page is asked for this far before the top. */
  const loadDistance = 600;
  /** Within this of the end, the view follows new text. */
  const followDistance = 40;

  let { chat }: { chat: ChatRow } = $props();

  const history = $derived(helper.rows.findHistory(chat.id));
  const hasOlder = $derived(history?.before !== null);
  const items = $derived(history?.status === "ready" ? buildThread(helper.rows.chatRows(chat.id), hasOlder) : []);

  let scroller: HTMLElement;
  let scrollerHeight = $state(0);
  /** The end of the chat is in view, so it stays in view as the chat grows. */
  let isFollowing = true;
  let drawnBefore: number | null | undefined;

  $effect(() => helper.openChat(chat.id));

  function checkFollowing(): void {
    isFollowing = scroller.scrollHeight - scroller.scrollTop - scroller.clientHeight < followDistance;
  }

  function scrollToEnd(): void {
    scroller.scrollTop = scroller.scrollHeight;
  }

  function loadOlderNearTop(): void {
    if (hasOlder && scroller.scrollTop < loadDistance) void helper.loadOlder(chat.id);
  }

  function handleScroll(): void {
    checkFollowing();
    loadOlderNearTop();
  }

  onMount(() => {
    scrollToEnd();
    loadOlderNearTop();
  });

  $effect(() => {
    if (scrollerHeight > 0 && isFollowing) scrollToEnd();
  });

  // Runs before new rows are drawn. The end stays in view, or what is being read stays where it is when rows are added above it.
  $effect.pre(() => {
    const before = history?.before;
    if (items.length === 0 || !scroller) return;
    const isOlderPage = before !== drawnBefore;
    drawnBefore = before;
    checkFollowing();
    const distanceFromEnd = scroller.scrollHeight - scroller.scrollTop;
    void tick().then(() => {
      if (isFollowing) scrollToEnd();
      else if (isOlderPage) scroller.scrollTop = scroller.scrollHeight - distanceFromEnd;
      loadOlderNearTop();
    });
  });
</script>

<div class="scroller" bind:this={scroller} bind:clientHeight={scrollerHeight} onscroll={handleScroll}>
  <div class="column">
    {#if history?.status === "failed"}
      <Notice title="The chat didn't load">
        {#snippet footer()}<Button onclick={() => helper.openChat(chat.id)}>Retry</Button>{/snippet}
      </Notice>
    {/if}
    <Thread {items} />
    {#if chat.last_error}<div class="error"><Notice title="The agent didn't start">{chat.last_error}</Notice></div>{/if}
  </div>
</div>
<div class="composer">
  <textarea disabled aria-label="Message" placeholder="Message {chat.agent ? agentNames[chat.agent] : ''}"></textarea>
</div>

<style>
  .scroller {
    flex: 1;
    min-height: 0;
    /* The first thing in the thread brings its own space above it. */
    padding: 4px 24px 0;
    display: flex;
    flex-direction: column;
    overflow: hidden auto;
    overflow-anchor: none;

    @media (width < 720px) {
      padding: 4px 16px 0;
    }
  }

  .column {
    width: 100%;
    max-width: 800px;
    margin-top: auto;
  }

  .error {
    margin-top: 12px;
  }

  .composer {
    flex: none;
    padding: 12px 24px 20px;

    @media (width < 720px) {
      padding: 12px 16px 16px;
    }
  }

  textarea {
    display: block;
    width: 100%;
    max-width: 800px;
    height: 92px;
    padding: 12px 14px;
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-large);
    background: var(--background);
    box-shadow: var(--shadow-medium);
    resize: none;

    &::placeholder {
      color: var(--text-tertiary);
    }

    @media (width < 720px) {
      height: 56px;
      padding: 15px 14px;
      font-size: 16px;
    }
  }
</style>
