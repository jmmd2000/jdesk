<script lang="ts">
  import { resolve } from "$app/paths";
  import Markdown from "$lib/chat/Markdown.svelte";
  import TurnStatus from "$lib/chat/TurnStatus.svelte";
  import { showUnseen } from "$lib/chats/approvals";
  import { chatTitle } from "$lib/chats/labels";
  import { formatWhen } from "$lib/chats/times";
  import { clock } from "$lib/clock.svelte";
  import Button from "$lib/components/Button.svelte";
  import Icon from "$lib/components/Icon.svelte";
  import { describeProblem } from "$lib/data/problems";
  import { helper } from "$lib/helper.svelte";
  import type { ProjectSummaryState, UpdateCost } from "$lib/messages/replies";
  import type { ProjectRow } from "$lib/messages/rows";
  import { summaryWriter } from "./summaryWriter";

  /** The project's summary, which goes out with the first message of a new chat. */
  let { project, current, remove }: { project: ProjectRow; current: ProjectSummaryState; remove: () => void } = $props();

  const title = $derived(`Summary of ${project.name}`);
  const summary = $derived(current.summary);
  /** Each part in the words of the chats, without the chats that have nothing under it. */
  const parts = $derived([
    { title: "Decided", chats: (summary?.chats ?? []).map(chat => ({ id: chat.chat_id, text: chat.decided })).filter(chat => chat.text !== "") },
    { title: "Left", chats: (summary?.chats ?? []).map(chat => ({ id: chat.chat_id, text: chat.left })).filter(chat => chat.text !== "") },
  ]);

  /** What an update takes, once it was asked for and until it is started. */
  let cost = $state.raw<UpdateCost | null>(null);
  let refused = $state<string | null>(null);
  const problem = $derived(refused ?? current.problem);

  function count(number: number, noun: string): string {
    return `${number} ${noun}${number === 1 ? "" : "s"}`;
  }

  function titleOf(chatID: string): string {
    const chat = helper.rows.findChat(chatID);
    return chat ? chatTitle(chat) : "New chat";
  }

  async function attempt(action: () => Promise<void>): Promise<void> {
    refused = null;
    try {
      await action();
    } catch (error) {
      refused = `${describeProblem(error)}.`;
    }
  }

  /** An update that sends nothing needs no yes. */
  async function askCost(): Promise<void> {
    const found = await helper.actions.readUpdateCost(project.id);
    if (found.turns > 0) cost = found;
    else await helper.actions.updateProjectSummary(project.id);
  }

  async function update(): Promise<void> {
    cost = null;
    await helper.actions.updateProjectSummary(project.id);
  }
</script>

<section aria-label={title}>
  <header>
    <Icon name="file" />
    <h2>{title}</h2>
    {#if summary}<span class="origin">{summaryWriter(summary)} · {formatWhen(summary.written_at, clock.minute)}</span>{/if}
    <button type="button" class="remove" aria-label="Remove the summary" onclick={remove}><Icon name="close" /></button>
  </header>
  {#if summary}
    <div class="text">
      {#if summary.done}
        <h3>Done</h3>
        <Markdown text={showUnseen(summary.done)} />
      {/if}
      {#each parts as part (part.title)}
        {#if part.chats.length > 0}
          <h3>{part.title}</h3>
          {#each part.chats as chat (chat.id)}
            <a class="from" href={resolve("/chat/[id]", { id: chat.id })}>{titleOf(chat.id)}</a>
            <Markdown text={showUnseen(chat.text)} />
          {/each}
        {/if}
      {/each}
    </div>
  {/if}
  {#if problem && current.asked_at === null}<p role="alert">{problem}</p>{/if}
  <footer>
    {#if current.asked_at !== null}
      <TurnStatus label="Writing" startedAt={current.asked_at} tone="accent" />
    {:else if cost}
      <span>{cost.chats > 0 ? `Sums up ${count(cost.chats, "chat")} first. ` : ""}Takes {count(cost.turns, "turn")}</span>
      <span class="actions"><Button onclick={() => (cost = null)}>Cancel</Button><Button variant="primary" onclick={() => attempt(update)}>Update</Button></span>
    {:else}
      <span>{current.uncovered_chats > 0 ? `${count(current.uncovered_chats, "chat")} with newer turns` : ""}</span>
      <span class="actions"><Button onclick={() => attempt(askCost)}>Update</Button></span>
    {/if}
  </footer>
</section>

<style>
  section {
    margin-bottom: 12px;
    padding: 12px 14px;
    border: 1px solid var(--border);
    border-radius: var(--radius-large);
    background: var(--background);
  }

  header {
    margin-bottom: 8px;
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: calc(12px * var(--text-scale));
    color: var(--text-tertiary);

    & > :global(svg) {
      flex: none;
    }

    @media (width < 720px) {
      flex-wrap: wrap;
      margin-bottom: 0;
      font-size: calc(13px * var(--text-scale));
    }
  }

  h2,
  .origin {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  h2 {
    @media (width < 720px) {
      flex: 1 1 0;
    }

    font-size: inherit;
    font-weight: 500;
    color: var(--text-secondary);
  }

  .origin {
    flex: 0 100 auto;

    @media (width < 720px) {
      order: 1;
      flex: 1 0 100%;
      margin: -8px 0 4px 24px;
    }
  }

  .remove {
    flex: none;
    width: 24px;
    height: 24px;
    margin: -4px -4px -4px auto;
    border-radius: var(--radius-tiny);
    display: grid;
    place-items: center;

    &:hover {
      background: var(--fill);
      color: var(--text);
    }

    @media (width < 720px) {
      width: 44px;
      height: 44px;
      margin: -8px -12px 0 auto;
    }
  }

  .text {
    max-height: 40dvh;
    overflow: hidden auto;
    font-size: calc(13px * var(--text-scale));

    & :global(div) {
      line-height: 1.45;
    }

    @media (width < 720px) {
      font-size: calc(14px * var(--text-scale));
    }
  }

  h3 {
    margin-top: 12px;
    font-size: calc(12px * var(--text-scale));
    font-weight: 400;
    color: var(--text-tertiary);

    &:first-child {
      margin-top: 0;
    }

    @media (width < 720px) {
      font-size: calc(13px * var(--text-scale));
    }
  }

  .from {
    margin-top: 6px;
    display: inline-block;
    font-weight: 500;
    overflow-wrap: anywhere;
    text-decoration: none;

    &:hover {
      text-decoration: underline;
    }

    @media (width < 720px) {
      padding: 8px 0;
    }
  }

  footer {
    margin-top: 8px;
    min-height: 28px;
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 8px;
    font-size: calc(13px * var(--text-scale));
    color: var(--text-secondary);
  }

  .actions {
    margin-left: auto;
    display: flex;
    gap: 8px;
  }

  p[role="alert"] {
    margin-top: 8px;
    font-size: calc(13px * var(--text-scale));
    color: var(--text-secondary);
  }
</style>
