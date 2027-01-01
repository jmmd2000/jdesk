<script lang="ts">
  import type { Snippet } from "svelte";
  import Button from "$lib/components/Button.svelte";
  import CopyButton from "$lib/components/CopyButton.svelte";

  interface Props {
    source: string;
    /** What the source is drawn as. */
    name: string;
    /** Why it can't be drawn. The source is shown then. */
    problem?: string | null;
    children: Snippet;
  }

  /** Something in a reply that is drawn from its source, with a way to see the source. */
  let { source, name, problem = null, children }: Props = $props();

  let isSource = $state(false);
</script>

<figure>
  <figcaption>
    {#if problem}<span>{problem}</span>{:else}<CopyButton text={source} /><Button variant="quiet" isSmall onclick={() => (isSource = !isSource)}>{isSource ? name : "Source"}</Button>{/if}
  </figcaption>
  {#if isSource || problem}<div class="code-block source"><pre><code>{source}</code></pre></div>{:else}<div class="body">{@render children()}</div>{/if}
</figure>

<style>
  figure {
    margin-inline: 0;
    border: 1px solid var(--border);
    border-radius: var(--radius-medium);
    /* Nothing that is drawn can be placed over the rest of the page. */
    contain: paint;
  }

  figcaption {
    padding: 4px 4px 0;
    display: flex;
    justify-content: flex-end;
  }

  span {
    margin-right: auto;
    padding: 8px 12px 4px;
    font-size: calc(13px * var(--text-scale));
    white-space: pre-wrap;
    color: var(--text-secondary);
  }

  .body {
    padding: 4px 16px 20px;
    overflow: auto hidden;
  }

  .source {
    margin: 4px 16px 14px;
  }
</style>
