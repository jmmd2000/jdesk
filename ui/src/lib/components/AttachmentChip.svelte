<script lang="ts">
  import { showUnseen } from "$lib/chats/approvals";
  import { formatSize, isImage } from "$lib/chats/attachments";
  import { contentAddress } from "$lib/data/content";
  import type { Attachment } from "$lib/messages/rows";
  import Icon from "./Icon.svelte";

  /** An image or a file by its name. With no `remove` it can only be looked at. */
  let { attachment, remove }: { attachment: Attachment; remove?: () => void } = $props();

  const name = $derived(showUnseen(attachment.name));
</script>

<div>
  <span class="picture">
    {#if isImage(attachment)}<img src={contentAddress(attachment.hash)} alt="" />{:else}<Icon name="file" />{/if}
  </span>
  <span class="words"><b title={name}>{name}</b><small>{formatSize(attachment.size)}</small></span>
  {#if remove}<button type="button" aria-label="Remove {name}" onclick={remove}><Icon name="close" /></button>{/if}
</div>

<style>
  div {
    max-width: 240px;
    height: 44px;
    padding: 0 12px 0 4px;
    border: 1px solid var(--border);
    border-radius: var(--radius-medium);
    background: var(--background);
    display: flex;
    align-items: center;
    gap: 8px;

    &:has(button) {
      padding-right: 4px;
    }
  }

  .picture {
    flex: none;
    width: 34px;
    height: 34px;
    border-radius: var(--radius-tiny);
    background: var(--fill);
    display: grid;
    place-items: center;
    overflow: hidden;
    color: var(--text-tertiary);
  }

  img {
    width: 34px;
    height: 34px;
    object-fit: cover;
  }

  .words {
    min-width: 0;
    display: grid;
    line-height: 1.3;
  }

  b {
    font-size: calc(13px * var(--text-scale));
    font-weight: 500;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  small {
    font-size: calc(12px * var(--text-scale));
    font-weight: 400;
    color: var(--text-tertiary);
  }

  button {
    flex: none;
    width: 28px;
    height: 34px;
    border-radius: var(--radius-tiny);
    display: grid;
    place-items: center;
    color: var(--text-tertiary);

    &:hover {
      background: var(--fill);
      color: var(--text);
    }

    @media (width < 720px) {
      width: 44px;
      height: 44px;
      margin-right: -4px;
    }
  }
</style>
