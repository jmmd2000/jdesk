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
  <div class="code-block"><pre><code>{showUnseen(text)}</code></pre></div>
{/if}

<style>
  p {
    font-size: calc(13px * var(--text-scale));
    color: var(--text-secondary);
  }
</style>
