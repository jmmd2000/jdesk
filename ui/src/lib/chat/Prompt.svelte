<script lang="ts">
  import { showUnseen } from "$lib/chats/approvals";
  import { isImage } from "$lib/chats/attachments";
  import { isTooLong, shownLines } from "$lib/chats/promptFold";
  import AttachmentChip from "$lib/components/AttachmentChip.svelte";
  import Button from "$lib/components/Button.svelte";
  import { contentAddress } from "$lib/data/content";
  import type { Attachment } from "$lib/messages/rows";
  import type { Attachment as ElementAttachment } from "svelte/attachments";

  /** A message that was sent, with its images and the names of its files. A long one is cut. `isWanted` is set when a link led to it, and it is whole then. */
  let { text, attachments, isWanted = false }: { text: string; attachments: Attachment[]; isWanted?: boolean } = $props();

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

<div class="card">
  {#if text}
    <p class={{ isCut: isLong && !isOpen }} style:--shown-lines={shownLines} {@attach measure}>{text}</p>
    {#if isLong}
      <div class="more"><Button variant="quiet" isSmall aria-expanded={isOpen} onclick={() => (isOpen = !isOpen)}>{isOpen ? "Show less" : "Show more"}</Button></div>
    {/if}
  {/if}
  {#if attachments.length > 0}
    <ul>
      {#each attachments as attachment, index (index)}
        <li>
          {#if isImage(attachment)}
            <img src={contentAddress(attachment.hash)} alt={showUnseen(attachment.name)} title={showUnseen(attachment.name)} />
          {:else}
            <AttachmentChip {attachment} />
          {/if}
        </li>
      {/each}
    </ul>
  {/if}
</div>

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

  /* The size is fixed, so the thread doesn't move when an image arrives. */
  img {
    display: block;
    width: 240px;
    max-width: 100%;
    height: 160px;
    border: 1px solid var(--border);
    border-radius: var(--radius-medium);
    background: var(--background);
    object-fit: scale-down;
    font-size: 12px;
  }
</style>
