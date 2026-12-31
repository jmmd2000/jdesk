<script lang="ts">
  import { isImage } from "$lib/chats/attachments";
  import { isTooLong, shownLines } from "$lib/chats/promptFold";
  import AttachmentChip from "$lib/components/AttachmentChip.svelte";
  import Button from "$lib/components/Button.svelte";
  import type { Attachment } from "$lib/messages/rows";
  import type { Attachment as ElementAttachment } from "svelte/attachments";
  import PromptImages from "./PromptImages.svelte";

  /** A message that was sent, with its images above it and the names of its files. A long one is cut. `isWanted` is set when a link led to it, and it is whole then. */
  let { text, attachments, isWanted = false }: { text: string; attachments: Attachment[]; isWanted?: boolean } = $props();

  const images = $derived(attachments.filter(isImage));
  const files = $derived(attachments.filter(attachment => !isImage(attachment)));
  let isLong = $state(false);
  let isOpen = $derived(isWanted);

  /** The number of lines depends on the width, so it is read again when that changes. */
  const measure: ElementAttachment<HTMLElement> = paragraph => {
    const readLines = () => (isLong = isTooLong(Math.round(paragraph.scrollHeight / parseFloat(getComputedStyle(paragraph).lineHeight))));
    const observer = new ResizeObserver(readLines);
    readLines();
    observer.observe(paragraph);
    return () => observer.disconnect();
  };
</script>

{#if images.length > 0}<PromptImages attachments={images} />{/if}
{#if text || files.length > 0}
  <div class="card">
    {#if text}
      <p class={{ isCut: isLong && !isOpen }} style:--shown-lines={shownLines} {@attach measure}>{text}</p>
      {#if isLong}
        <div class="more"><Button variant="quiet" isSmall aria-expanded={isOpen} onclick={() => (isOpen = !isOpen)}>{isOpen ? "Show less" : "Show more"}</Button></div>
      {/if}
    {/if}
    {#if files.length > 0}
      <ul>
        {#each files as file, index (index)}<li><AttachmentChip attachment={file} /></li>{/each}
      </ul>
    {/if}
  </div>
{/if}

<style>
  /* On the right and filled, so it can't be taken for a reply. */
  .card {
    width: fit-content;
    max-width: 76%;
    margin-left: auto;
    padding: 12px 16px;
    border-radius: var(--radius-bubble);
    background: var(--bubble);
    display: grid;
    gap: 10px;

    @media (width < 720px) {
      max-width: 88%;
    }
  }

  p {
    min-width: 0;
    line-height: 1.55;
    white-space: pre-wrap;
    overflow-wrap: anywhere;

    &.isCut {
      display: -webkit-box;
      overflow: hidden;
      -webkit-box-orient: vertical;
      -webkit-line-clamp: var(--shown-lines);
      line-clamp: var(--shown-lines);
    }
  }

  /* The label starts where the text does. */
  .more {
    margin: -4px 0 -4px -9px;

    @media (width < 720px) {
      margin-left: -13px;
    }
  }

  ul {
    display: flex;
    flex-wrap: wrap;
    align-items: end;
    gap: 8px;
    margin-bottom: 4px;
  }
</style>
