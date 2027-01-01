<script lang="ts">
  import { mount, unmount } from "svelte";
  import type { Attachment } from "svelte/attachments";
  import { MarkdownText } from "$lib/chats/markdown";
  import CopyButton from "$lib/components/CopyButton.svelte";
  import Diagram from "./Diagram.svelte";
  import MarkdownDocument from "./MarkdownDocument.svelte";

  /** A document has larger headings than a reply. */
  let { text, isDocument = false }: { text: string; isDocument?: boolean } = $props();

  const markdown = new MarkdownText();
  const parts = $derived(markdown.draw(text));
  /** The blocks that have a button to copy them. */
  const code = $derived(parts.map(part => (part.type === "html" && part.html.includes("<pre>") ? part.html : "")).join(""));

  /** A line break at the end would run a command as soon as it is pasted in a terminal. */
  const codeOf = (block: HTMLElement) => block.textContent.replace(/\n$/, "");

  /** Puts a button on each code block that was drawn from the source. A document inside the text has its own blocks. */
  function addCopyButtons(source: string): Attachment<HTMLElement> {
    return element => {
      void source;
      const blocks = [...element.querySelectorAll<HTMLElement>("div > pre")].filter(block => block.closest("figure") === element.closest("figure"));
      const buttons = blocks.map(block => mount(CopyButton, { target: block.parentElement ?? element, props: { text: codeOf(block), variant: "plain" } }));
      return () => buttons.forEach(button => void unmount(button));
    };
  }
</script>

<div class={{ isDocument }} {@attach addCopyButtons(code)}>
  {#each parts as part, index (index)}
    {#if part.type === "html"}
      <!-- eslint-disable-next-line svelte/no-at-html-tags -- MarkdownText cleans the HTML -->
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
        font-size: calc(20px * var(--text-scale));
        letter-spacing: -0.016em;
      }

      &.isDocument h2 {
        margin-top: 28px;
        font-size: calc(16px * var(--text-scale));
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
        font: 500 calc(12.5px * var(--text-scale)) var(--mono);
        letter-spacing: 0;

        @media (width < 720px) {
          font-size: calc(13.5px * var(--text-scale));
        }
      }

      pre {
        padding: 14px 16px;
        border-radius: var(--radius-medium);
        background: var(--background-subtle);
        overflow: auto hidden;
        white-space: var(--code-space);
        overflow-wrap: var(--code-break);

        & code {
          padding: 0;
          background: none;
          font: 400 calc(13px * var(--text-scale)) / calc(22px * var(--text-scale)) var(--mono);
        }
      }

      div:has(> pre) {
        position: relative;

        & > button {
          position: absolute;
          top: 13px;
          right: 12px;
          opacity: 0;
          transition: opacity 120ms var(--ease);

          @media (pointer: coarse) {
            top: 7px;
            right: 8px;
            opacity: 1;
          }
        }

        /* The end of a long line can be scrolled clear of the button. */
        @media (pointer: coarse) {
          & > pre {
            padding-right: 80px;
          }
        }

        &:hover > button,
        & > button:focus-visible {
          opacity: 1;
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
        font-size: calc(13px * var(--text-scale));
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
