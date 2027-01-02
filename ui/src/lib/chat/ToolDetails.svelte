<script lang="ts">
  import { tick } from "svelte";
  import Button from "$lib/components/Button.svelte";
  import CopyButton from "$lib/components/CopyButton.svelte";
  import type { ToolCallRow } from "$lib/messages/rows";
  import { readToolText, type ToolText } from "./toolText";

  let { toolCall }: { toolCall: ToolCallRow } = $props();

  /** A command can print all the time, and each read takes its whole output. */
  const pauseBetweenReads = 500;

  const isCommand = $derived(toolCall.kind === "execute");
  const source = $derived(toolCall.change);
  let text = $state<ToolText | undefined>();
  let failed = $state(false);
  let all = $state(false);
  let attempt = $state(0);
  let outputBox = $state<HTMLPreElement>();

  let reading: AbortController | undefined;
  let next: boolean | undefined;
  let readAgainAt = 0;

  let pause: ReturnType<typeof setTimeout> | undefined;

  $effect(() => () => {
    clearTimeout(pause);
    reading?.abort();
  });

  $effect(() => {
    void source;
    void attempt;
    next = all;
    if (reading) return;
    clearTimeout(pause);
    pause = setTimeout(() => void read(), Math.max(0, readAgainAt - performance.now()));
  });

  async function read(): Promise<void> {
    const showAll = next;
    if (showAll === undefined) return;
    next = undefined;
    const controller = new AbortController();
    reading = controller;
    failed = false;
    try {
      const result = await readToolText(toolCall.id, showAll, controller.signal);
      if (controller.signal.aborted) return;
      const followsTail = !outputBox || outputBox.scrollHeight - outputBox.clientHeight - outputBox.scrollTop < 16;
      text = result;
      if (!showAll && isCommand && followsTail) {
        await tick();
        if (outputBox && !controller.signal.aborted) outputBox.scrollTop = outputBox.scrollHeight;
      }
    } catch {
      if (!controller.signal.aborted) failed = true;
    } finally {
      reading = undefined;
      readAgainAt = performance.now() + pauseBetweenReads;
      if (!controller.signal.aborted && next !== undefined) pause = setTimeout(() => void read(), pauseBetweenReads);
    }
  }
  async function wholeOutput(): Promise<string> {
    return (await readToolText(toolCall.id, true)).output ?? "";
  }
</script>

<div class="details" role="group" aria-label="Step details">
  {#if text}
    {#if text.input !== null}
      <section aria-label={isCommand ? "Command" : "Input"}>
        <header>
          <span>{isCommand ? "Command" : "Input"}</span>
          <CopyButton text={text.input} label={isCommand ? "Copy command" : "Copy input"} />
        </header>
        <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
        <pre tabindex="0">{text.input}</pre>
      </section>
    {/if}
    {#if text.output !== null || toolCall.ended_at === null}
      <section aria-label="Output">
        <header>
          <span>Output</span>
          {#if text.has_more}<Button isSmall disabled={all} onclick={() => (all = true)}>Show all</Button>{/if}
          {#if text.output !== null}<CopyButton text={text.has_more ? wholeOutput : text.output} label="Copy output" />{/if}
        </header>
        {#if text.output !== null}
          <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
          <pre tabindex="0" bind:this={outputBox}>{text.output}</pre>
        {:else}
          <p>Waiting for output</p>
        {/if}
      </section>
    {/if}
  {:else if !failed}
    <p role="status">Loading</p>
  {/if}
  {#if failed}
    <p role="alert">The call couldn't be read <Button isSmall onclick={() => (attempt += 1)}>Retry</Button></p>
  {/if}
</div>

<style>
  .details {
    display: grid;
    gap: 12px;
    min-width: 0;
    padding: 8px 0 16px 26px;

    @media (width < 720px) {
      padding-left: 0;
    }
  }

  section {
    min-width: 0;
  }

  header {
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: 28px;
    margin-bottom: 4px;
    color: var(--text-secondary);
    font-size: calc(13px * var(--text-scale));

    & > span {
      margin-right: auto;
    }
  }

  pre {
    max-height: 400px;
    padding: 10px 12px;
    background: var(--code-background);
    color: var(--code-text);
    border: 1px solid var(--code-border);
    border-radius: var(--radius-small);
    overflow: auto;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    font: 400 calc(12.5px * var(--text-scale))/1.55 var(--mono);
  }

  p {
    color: var(--text-tertiary);
    font-size: calc(13px * var(--text-scale));
  }
</style>
