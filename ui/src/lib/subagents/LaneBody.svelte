<script lang="ts">
  import Markdown from "$lib/chat/Markdown.svelte";
  import type { LaneWork } from "$lib/chats/lanes";
  import { summariseToolCalls } from "$lib/chats/toolSummary";
  import Button from "$lib/components/Button.svelte";
  import LaneEntries from "./LaneEntries.svelte";

  /** `note` stands beside the prompt. `wantedCallID` is the call that a link led to. */
  let { work, note = "", wantedCallID }: { work: LaneWork; note?: string; wantedCallID?: string } = $props();

  const longPrompt = 600;
  const isLong = $derived(work.prompt.length > longPrompt);
  let isWhole = $state(false);
</script>

{#if work.prompt}
  <section>
    <h4>Prompt<span>{note}</span></h4>
    <div class={["text", { isCut: isLong && !isWhole }]}><Markdown text={work.prompt} /></div>
    {#if isLong}<Button variant="quiet" isSmall onclick={() => (isWhole = !isWhole)}>{isWhole ? "Show less" : "Show all"}</Button>{/if}
  </section>
{/if}
{#if work.steps.length > 0}
  <section>
    <h4>Work<span>{summariseToolCalls(work.toolCalls).join(", ")}</span></h4>
    <LaneEntries entries={work.steps} {wantedCallID} />
  </section>
{/if}
{#if work.answer}
  <section>
    <h4>Answer</h4>
    <div class="text"><Markdown text={work.answer} /></div>
  </section>
{/if}

<style>
  section {
    padding-top: 16px;
  }

  h4 {
    margin: 0 0 4px;
    display: flex;
    justify-content: space-between;
    gap: 12px;
    font-size: calc(13px * var(--text-scale));
    font-weight: 600;
  }

  h4 span {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-weight: 400;
    color: var(--text-tertiary);
  }

  .text {
    font-size: calc(14px * var(--text-scale));
  }

  .isCut {
    max-height: 140px;
    overflow: hidden;
    mask-image: linear-gradient(black 60%, transparent);
  }
</style>
