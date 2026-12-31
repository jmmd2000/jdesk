<script lang="ts">
  import Markdown from "$lib/chat/Markdown.svelte";
  import { showUnseen } from "$lib/chats/approvals";
  import Button from "$lib/components/Button.svelte";
  import { readContentText } from "$lib/data/content";
  import { describeProblem } from "$lib/data/problems";

  /** Markdown or plain text, fetched when it is drawn. */
  let { hash, isMarkdown }: { hash: string; isMarkdown: boolean } = $props();

  let text = $state.raw<string | null>(null);
  let problem = $state<string | null>(null);

  async function load(): Promise<void> {
    problem = null;
    try {
      text = (await readContentText(hash)).replaceAll("\r\n", "\n");
    } catch (error) {
      problem = `The artefact didn't load. ${describeProblem(error)}.`;
    }
  }

  void load();
</script>

{#if problem}
  <p role="alert">{problem} <Button onclick={() => void load()}>Retry</Button></p>
{:else if text !== null && isMarkdown}
  <Markdown {text} isDocument />
{:else if text !== null}
  <pre>{showUnseen(text)}</pre>
{/if}

<style>
  pre {
    font: 400 calc(12px * var(--text-scale)) / calc(20px * var(--text-scale)) var(--mono);
    letter-spacing: 0;
    tab-size: 4;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }

  p {
    font-size: calc(13px * var(--text-scale));
    color: var(--text-secondary);
  }
</style>
