<script lang="ts">
  import { showUnseen } from "$lib/chats/approvals";
  import { isImage } from "$lib/chats/attachments";
  import AttachmentChip from "$lib/components/AttachmentChip.svelte";
  import { contentAddress } from "$lib/data/content";
  import type { Attachment } from "$lib/messages/rows";

  /** A message that was sent, with its images and the names of its files. */
  let { text, attachments }: { text: string; attachments: Attachment[] } = $props();
</script>

<div class="card">
  {#if text}<p>{text}</p>{/if}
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
