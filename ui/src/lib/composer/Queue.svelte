<script lang="ts">
  import { showUnseen } from "$lib/chats/approvals";
  import { agentNames } from "$lib/chats/labels";
  import type { WaitingMessages } from "$lib/chats/queue";
  import Button from "$lib/components/Button.svelte";
  import type { Agent, QueuedPrompt } from "$lib/messages/rows";

  const summary = ({ text, attachments }: QueuedPrompt) => [text, ...attachments.map(attachment => showUnseen(attachment.name))].filter(part => part !== "").join(" · ");

  let { waiting, agent, release, remove }: { waiting: WaitingMessages; agent: Agent | null; release: () => void; remove: (promptID: string) => void } = $props();
  const sent = $derived(waiting.prompts.filter(prompt => prompt.goes_in));
  const queued = $derived(waiting.prompts.filter(prompt => !prompt.goes_in));
  const agentName = $derived(agent === "claude" ? "Claude" : agent ? agentNames[agent] : "The agent");
  const sentLabel = $derived(`Sent. ${agentName} reads these after this step.`);
</script>

<section aria-label={queued.length === 0 ? sentLabel : waiting.label}>
  {#if sent.length > 0}
    <header><h2>{sentLabel}</h2></header>
    <ul>
      {#each sent as prompt (prompt.id)}
        <li><p>{summary(prompt)}</p></li>
      {/each}
    </ul>
  {/if}
  {#if queued.length > 0}
    {#if waiting.isHeld}
      <header>
        <i></i>{waiting.label}
        <Button onclick={release}>Send</Button>
      </header>
    {/if}
    <ul>
      {#each queued as prompt (prompt.id)}
        <li>
          <p>
            {#if !waiting.isHeld}<b>{waiting.label}:</b>{/if}{summary(prompt)}
          </p>
          <Button variant="quiet" onclick={() => remove(prompt.id)}>Remove</Button>
        </li>
      {/each}
    </ul>
  {/if}
</section>

<style>
  section {
    max-height: var(--waiting-height, 30dvh);
    margin-bottom: 8px;
    border: 1px dashed var(--border-strong);
    border-radius: var(--radius-medium);
    overflow: hidden auto;
    font-size: calc(13px * var(--text-scale));

    @media (width < 720px) {
      font-size: calc(14px * var(--text-scale));
    }
  }

  header,
  li {
    min-height: 34px;
    padding: 0 4px 0 14px;
    display: flex;
    align-items: center;
    gap: 8px;

    @media (width < 720px) {
      min-height: 46px;
      padding-right: 0;
    }
  }

  li:not(:has(:global(button))) {
    padding-right: 14px;
  }

  header {
    padding-block: 4px;
    font-weight: 500;
    border-bottom: 1px dashed var(--border-strong);

    & > :global(button) {
      margin-left: auto;
    }

    @media (width < 720px) {
      padding-right: 4px;
    }
  }

  h2 {
    margin: 0;
    font: inherit;
  }

  i {
    flex: none;
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--warning);
  }

  p {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--text-secondary);
  }

  b {
    margin-right: 4px;
    font-weight: 500;
    color: var(--text);
  }
</style>
