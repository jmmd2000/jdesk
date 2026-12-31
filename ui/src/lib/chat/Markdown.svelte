<script lang="ts">
  import { renderMarkdown } from "$lib/chats/markdown";
  import Diagram from "./Diagram.svelte";
  import MarkdownDocument from "./MarkdownDocument.svelte";

  /** A document has larger headings than a reply. */
  let { text, isDocument = false }: { text: string; isDocument?: boolean } = $props();
</script>

<div class={{ isDocument }}>
  {#each renderMarkdown(text) as part, index (index)}
    {#if part.type === "html"}
      <!-- eslint-disable-next-line svelte/no-at-html-tags -- renderMarkdown cleans the HTML -->
      {@html part.html}
    {:else if part.type === "diagram"}
      <Diagram source={part.source} />
    {:else}
      <MarkdownDocument source={part.source} />
    {/if}
  {/each}
</div>

<style>
  div {
    line-height: 1.75;
    max-width: 110ch;
    overflow-wrap: anywhere;

    @media (width < 720px) {
      line-height: 1.55;
    }

    & :global {
      & > * + * {
        margin-top: 16px;
      }

      h1,
      h2,
      h3,
      h4,
      h5,
      h6 {
        margin-top: 28px;
        font-size: 1em;
        font-weight: 600;
        line-height: 1.5;
      }

      h1,
      h2 {
        font-size: 1.15em;
      }

      &.isDocument h1 {
        font-size: 20px;
        letter-spacing: -0.016em;
      }

      &.isDocument h2 {
        margin-top: 28px;
        font-size: 16px;
      }

      & > :first-child {
        margin-top: 0;
      }

      strong {
        font-weight: 600;
      }

      a {
        text-underline-offset: 2px;
        text-decoration-color: var(--text-tertiary);
      }

      ul,
      ol {
        padding-left: 20px;
      }

      ul {
        list-style: disc;
      }

      ol {
        list-style: decimal;
      }

      li + li,
      li > ul,
      li > ol {
        margin-top: 8px;
      }

      li::marker {
        color: var(--text-tertiary);
      }

      code {
        padding: 2px 5px;
        border-radius: var(--radius-tiny);
        background: var(--fill);
        font: 500 12.5px var(--mono);
        letter-spacing: 0;

        @media (width < 720px) {
          font-size: 13.5px;
        }
      }

      pre {
        padding: 14px 16px;
        border-radius: var(--radius-medium);
        background: var(--background-subtle);
        overflow: auto hidden;
        overflow-wrap: normal;

        & code {
          padding: 0;
          background: none;
          font: 400 13px/22px var(--mono);
        }
      }

      blockquote {
        margin-inline: 0;
        padding-left: 14px;
        border-left: 2px solid var(--border-strong);
        color: var(--text-secondary);
      }

      hr {
        margin-block: 20px;
        border: 0;
        border-top: 1px solid var(--border);
      }

      table {
        display: block;
        width: max-content;
        max-width: 100%;
        border-collapse: collapse;
        overflow: auto hidden;
        overflow-wrap: normal;
        font-size: 13px;
      }

      th,
      td {
        padding: 6px 12px 6px 0;
        border-bottom: 1px solid var(--border);
        text-align: left;
        vertical-align: top;
      }

      th {
        font-weight: 500;
        color: var(--text-secondary);
      }
    }
  }
</style>
