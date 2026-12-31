<script lang="ts">
  import { showUnseen } from "$lib/chats/approvals";
  import ImageViewer from "$lib/components/ImageViewer.svelte";
  import { contentAddress } from "$lib/data/content";
  import type { Attachment } from "$lib/messages/rows";

  /** The images of a message, beside its bubble. A click opens one over the page. */
  let { attachments }: { attachments: Attachment[] } = $props();

  const images = $derived(attachments.map(({ hash, name }) => ({ address: contentAddress(hash), name: showUnseen(name) })));
  let openIndex = $state<number | null>(null);
</script>

<ul class={{ isAlone: images.length === 1 }}>
  {#each images as image, index (index)}
    <li>
      <button type="button" aria-haspopup="dialog" title={image.name} onclick={() => (openIndex = index)}><img src={image.address} alt={image.name} /></button>
    </li>
  {/each}
</ul>
{#if openIndex !== null}<ImageViewer {images} index={openIndex} close={() => (openIndex = null)} />{/if}

<style>
  ul {
    max-width: 78%;
    margin: 0 0 10px auto;
    display: flex;
    flex-wrap: wrap;
    justify-content: end;
    gap: 8px;

    @media (width < 720px) {
      max-width: 88%;
    }
  }

  button {
    display: block;
    border-radius: var(--radius-large);
    cursor: zoom-in;
  }

  /* The size is fixed, so the thread doesn't move when an image arrives. */
  img {
    display: block;
    width: 200px;
    max-width: 100%;
    height: 140px;
    border: 1px solid var(--border);
    border-radius: var(--radius-large);
    background: var(--background-subtle);
    object-fit: cover;
    font-size: calc(12px * var(--text-scale));
    transition: border-color 120ms var(--ease);

    button:hover & {
      border-color: var(--text-tertiary);
    }

    .isAlone & {
      width: 360px;
      height: 240px;
    }

    @media (width < 720px) {
      width: 148px;
      height: 104px;

      .isAlone & {
        width: 280px;
        height: 188px;
      }
    }
  }
</style>
