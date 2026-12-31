<script lang="ts">
  import { showUnseen } from "$lib/chats/approvals";
  import type { WaitingMessages } from "$lib/chats/queue";
  import Button from "$lib/components/Button.svelte";
  import type { QueuedPrompt } from "$lib/messages/rows";

  const summary = ({ text, attachments }: QueuedPrompt) => [text, ...attachments.map(attachment => showUnseen(attachment.name))].filter(part => part !== "").join(" · ");

  let { waiting, release, remove }: { waiting: WaitingMessages; release: () => void; remove: (promptID: string) => void } = $props();
</script>

<section aria-label={waiting.label}>
  {#if waiting.isHeld}
    <header>
      <i></i>{waiting.label}
      <Button onclick={release}>Send</Button>
    </header>
  {/if}
  <ul>
    {#each waiting.prompts as prompt (prompt.id)}
      <li>
        <p>
          {#if prompt.goes_in}<b>Goes in at the next step:</b>{:else if !waiting.isHeld}<b>{waiting.label}:</b>{/if}{summary(prompt)}
        </p>
        {#if !prompt.goes_in}<Button variant="quiet" onclick={() => remove(prompt.id)}>Remove</Button>{/if}
      </li>
    {/each}
  </ul>
</section>

<style>
  section {
    max-height: 30dvh;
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
