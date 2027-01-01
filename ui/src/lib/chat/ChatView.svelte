<script lang="ts">
  import { onMount, tick, untrack } from "svelte";
  import ArchivedBox from "$lib/archive/ArchivedBox.svelte";
  import { findLanding } from "$lib/chats/landing";
  import { agentNames } from "$lib/chats/labels";
  import { startingPrompt } from "$lib/chats/queue";
  import { buildThread } from "$lib/chats/thread";
  import { findRunningTurn } from "$lib/chats/turns";
  import Button from "$lib/components/Button.svelte";
  import Icon from "$lib/components/Icon.svelte";
  import Notice from "$lib/components/Notice.svelte";
  import ChatComposer from "$lib/composer/ChatComposer.svelte";
  import { draftFor } from "$lib/composer/drafts.svelte";
  import { helper } from "$lib/helper.svelte";
  import ChatLoading from "$lib/loading/ChatLoading.svelte";
  import { endRun, hasRun } from "$lib/loading/loadingRun";
  import { lateAnswers } from "$lib/requests/lateAnswers";
  import type { ChatRow } from "$lib/messages/rows";
  import Prompt from "./Prompt.svelte";
  import Thread from "./Thread.svelte";
  import TurnStatus from "./TurnStatus.svelte";

  /** The next page is asked for this far before the top. */
  const loadDistance = 600;
  /** The rest of a chat takes longer than this, in milliseconds, before a line says that it is being read. */
  const quietWait = 1_000;
  /** Within this of the end, the view follows new text. */
  const followDistance = 40;

  interface Props {
    chat: ChatRow;
    /** A tool call to open the chat at, in place of its end. */
    wantedCallID: string | null;
    /** A subagent whose lane to open the chat at. */
    wantedSubagentID: string | null;
    /** A message to open the chat at. */
    wantedMessage: { id: string; position: number } | null;
  }

  let { chat, wantedCallID, wantedSubagentID, wantedMessage }: Props = $props();

  const history = $derived(helper.rows.findHistory(chat.id));
  const hasOlder = $derived(history?.before !== null);
  const rows = $derived(helper.rows.chatRows(chat.id));
  /** The text in front of a chat's first message is a summary, because nothing was handed over yet. */
  const hasSummary = $derived(rows.messages.some(message => message.role === "handover" && rows.turns.get(message.turn_id)?.segment_id === rows.segments[0]?.id));
  const items = $derived(history?.status === "ready" ? buildThread(rows, hasOlder, { isStopping: chat.state === "stopping", keptIDs: lateAnswers }) : []);

  // svelte-ignore state_referenced_locally
  const draft = draftFor(chat.id);
  const ownPrompt = $derived(draft.sending && !hasPrompt(draft.sending.id) ? draft.sending : null);
  const starting = $derived(startingPrompt(chat, rows));
  const isStarting = $derived(!starting && !chat.queue_held && (chat.state === "idle" || (chat.state === "working" && !findRunningTurn(rows))));

  function hasPrompt(promptID: string): boolean {
    return chat.queue.some(prompt => prompt.id === promptID) || rows.messages.some(message => message.id === `${promptID}-message`);
  }

  $effect(() => {
    const attempt = draft.sending ?? draft.uncertain;
    if (attempt && hasPrompt(attempt.id)) untrack(() => draft.confirm(attempt.id));
  });

  /** Only the messages are there. The helper reads the rest now that the chat is open. */
  const isPartial = $derived(rows.segments.some(segment => segment.messages_only && !segment.hidden));

  // A new chat gets a new component.
  // svelte-ignore state_referenced_locally
  let isArriving = $state(history?.status !== "ready" || hasRun(chat.id));
  let column = $state<HTMLElement>();

  let isSlow = $state(false);

  $effect(() => {
    const timer = setTimeout(() => (isSlow = true), quietWait);
    return () => clearTimeout(timer);
  });

  let scroller: HTMLElement;
  let scrollerHeight = $state(0);
  /** The end of the chat is in view, so it stays in view as the chat grows. */
  let isFollowing = true;
  let columnHeight = $state(0);
  /** The newest change to the chat when its end went out of view. Null while the end is in view. */
  let leftAtChange = $state<number | null>(null);
  const hasNewBelow = $derived(leftAtChange !== null && helper.rows.latestChange(chat.id) > leftAtChange);
  let drawnBefore: number | null | undefined;

  let visibility = $state<DocumentVisibilityState>("visible");
  /** The newest change the helper was told about. */
  let toldChange = 0;

  $effect(() => helper.openChat(chat.id));

  /** The changes tell where the call is, also when it is from before the loaded pages. The list of subagents does the same for a lane. */
  const wantedCall = $derived(wantedCallID === null ? undefined : helper.rows.findToolCall(wantedCallID));
  const wantedSubagent = $derived(rows.subagents.find(subagent => subagent.id === wantedSubagentID));
  const wantedRow = $derived(wantedCall ?? wantedSubagent ?? wantedMessage);
  const landing = $derived(wantedMessage ? findLanding(items, rows.messages, wantedMessage.id) : null);
  let shownID: string | null = null;

  $effect(() => {
    if (wantedCallID !== null) helper.openChanges(chat.id);
    if (wantedSubagentID !== null && helper.offers("subagents")) helper.openSubagents(chat.id);
  });

  // A turn that runs changes several times a second, so the chat is marked as seen when the turn ends or waits.
  $effect(() => {
    const isBusy = chat.state === "working" || chat.state === "stopping";
    if (visibility === "hidden" || isBusy || history?.status !== "ready") return;
    const change = Math.max(helper.rows.latestChange(chat.id), chat.activity_change);
    if (change > Math.max(chat.seen_change, toldChange)) void markSeen(change);
  });

  async function markSeen(change: number): Promise<void> {
    toldChange = change;
    try {
      await helper.actions.markSeen(chat.id, change);
    } catch {
      // The next change to a row tries again.
      toldChange = 0;
    }
  }

  function checkFollowing(): void {
    isFollowing = scroller.scrollHeight - scroller.scrollTop - scroller.clientHeight < followDistance;
    if (isFollowing) leftAtChange = null;
    else leftAtChange ??= helper.rows.latestChange(chat.id);
  }

  function scrollToEnd(): void {
    scroller.scrollTop = scroller.scrollHeight;
  }

  function showNewest(): void {
    scrollToEnd();
    checkFollowing();
  }

  $effect(() => {
    if (!ownPrompt) return;
    if (isArriving) {
      endRun(chat.id);
      isArriving = false;
    }
    untrack(showNewest);
  });

  function loadOlderNearTop(): void {
    if (hasOlder && scroller.scrollTop < loadDistance) void helper.loadOlder(chat.id);
  }

  function handleScroll(): void {
    // The browser can report a scroll just after another page has taken the chat's place.
    if (!scroller) return;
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

  // A group that is opened, or an image that arrives, moves the end without a scroll.
  $effect(() => {
    if (columnHeight > 0) untrack(checkFollowing);
  });

  // Runs before new rows are drawn. The end stays in view, or what is being read stays where it is when rows are added above it.
  $effect.pre(() => {
    const before = history?.before;
    if (items.length === 0 || !scroller) return;
    const isOlderPage = before !== drawnBefore;
    drawnBefore = before;
    untrack(checkFollowing);
    const distanceFromEnd = scroller.scrollHeight - scroller.scrollTop;
    void tick().then(() => {
      // Another page may have taken the chat's place meanwhile.
      if (!scroller) return;
      if (isFollowing) scrollToEnd();
      else if (isOlderPage) scroller.scrollTop = scroller.scrollHeight - distanceFromEnd;
      loadOlderNearTop();
    });
  });
  $effect(() => {
    // The rows are read anew when the rest of the chat has come in, and the place has moved then.
    if (history?.status !== "ready") shownID = null;
    if (!wantedRow || wantedRow.id === shownID || history?.status !== "ready") return;
    shownID = wantedRow.id;
    // With no position, only the pages that are loaded are searched.
    void showPosition(wantedRow.position ?? Infinity);
  });

  /** Loads older pages until the wanted row is among them, then scrolls to it. */
  async function showPosition(position: number): Promise<void> {
    let before = helper.rows.findHistory(chat.id)?.before ?? null;
    while (before !== null && position < before) {
      await helper.loadOlder(chat.id);
      const next = helper.rows.findHistory(chat.id)?.before ?? null;
      // The page didn't load, so the chat stays where it is.
      if (next === before) return;
      before = next;
    }
    await tick();
    isFollowing = false;
    scroller?.querySelector("[data-wanted]")?.scrollIntoView({ block: "center" });
  }
</script>

<svelte:document bind:visibilityState={visibility} />

<div class="stage" style:--agent-colour={chat.agent ? `var(--agent-${chat.agent})` : null}>
  <div class="scroller" bind:this={scroller} bind:clientHeight={scrollerHeight} onscroll={handleScroll}>
    <div class="column" bind:this={column} bind:clientHeight={columnHeight}>
      {#if history?.status === "failed"}
        <Notice title="The chat didn't load">
          {#snippet footer()}<Button onclick={() => helper.openChat(chat.id)}>Retry</Button>{/snippet}
        </Notice>
      {/if}
      <Thread {chat} {items} {wantedCall} wantedSubagentID={wantedSubagent?.id ?? landing?.laneID} wantedMessageKey={landing?.itemKey} {hasSummary} />
      {#if starting}
        <div class="starting">
          <Prompt text={starting.text} attachments={starting.attachments} />
          <TurnStatus label="Starting {chat.agent ? agentNames[chat.agent] : 'the agent'}" tone="accent" />
        </div>
      {/if}
      {#if ownPrompt}
        <div class="starting">
          <Prompt text={ownPrompt.text} attachments={ownPrompt.attachments} />
          <TurnStatus label={isStarting ? `Starting ${chat.agent ? agentNames[chat.agent] : "the agent"}` : "Sending"} tone="accent" />
        </div>
      {/if}
      {#if isPartial && isSlow}<div class="starting"><TurnStatus label="Reading the rest of the chat" tone="accent" /></div>{/if}
      {#if chat.last_error}<div class="error"><Notice title="The agent didn't start">{chat.last_error}</Notice></div>{/if}
    </div>
  </div>
  {#if isArriving && chat.agent && history?.status !== "failed"}
    <ChatLoading id={chat.id} agent={chat.agent} content={column} isReady={history?.status === "ready"} onend={() => (isArriving = false)} />
  {:else if leftAtChange !== null}
    <div class="newest">
      <Button aria-label={hasNewBelow ? "Newest, with new text" : undefined} onclick={showNewest}
        >{#if hasNewBelow}<i></i>{:else}<Icon name="arrowDown" size={14} />{/if}Newest</Button
      >
    </div>
  {/if}
</div>
{#if chat.archived_at !== null}<ArchivedBox {chat} />{:else}<ChatComposer {chat} />{/if}

<style>
  .stage {
    position: relative;
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }

  .scroller {
    flex: 1;
    min-height: 0;
    /* The first thing in the thread brings its own space above it. */
    padding: 4px 24px 0;
    display: flex;
    flex-direction: column;
    overflow: hidden auto;
    /* The same room on both sides, so the chat stays in line with the message box under it. */
    scrollbar-gutter: stable both-edges;
    overflow-anchor: none;

    @media (width < 720px) {
      scrollbar-gutter: auto;
      padding: 4px 16px 0;
    }
  }

  .column {
    width: 100%;
    max-width: var(--chat-width);
    margin: auto auto 0;
    padding-bottom: 32px;
    font-size: calc(15px * var(--text-scale));
  }

  .newest {
    position: absolute;
    bottom: 4px;
    left: 50%;
    translate: -50%;
    border-radius: var(--radius-small);
    box-shadow: var(--shadow-medium);
    animation: appear 160ms var(--ease);
  }

  /* As wide as the arrow it takes the place of. */
  i {
    width: 8px;
    height: 8px;
    margin: 3px;
    border-radius: 50%;
    background: var(--agent-colour, var(--accent));
  }

  @keyframes appear {
    from {
      opacity: 0;
    }
  }

  .starting {
    margin-top: 48px;
    display: grid;
    gap: 20px;
  }

  .error {
    margin-top: 12px;
  }
</style>
