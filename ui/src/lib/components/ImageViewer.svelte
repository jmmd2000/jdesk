<script lang="ts" module>
  export interface ViewedImage {
    address: string;
    name: string;
  }
</script>

<script lang="ts">
  import type { Attachment } from "svelte/attachments";
  import Icon from "./Icon.svelte";

  /** One image over the whole page, with the others beside it. A click on it switches between the size of the window and its own. */
  let { images, index, close }: { images: ViewedImage[]; index: number; close: () => void } = $props();

  let place = $derived(index);
  let isFullSize = $state(false);

  const image = $derived(images[place]);

  let dialog: HTMLDialogElement;

  const open: Attachment<HTMLDialogElement> = element => element.showModal();

  function step(by: 1 | -1): void {
    const next = place + by;
    if (next < 0 || next >= images.length) return;
    place = next;
    isFullSize = false;
  }

  function handleKey(event: KeyboardEvent): void {
    if (event.key === "ArrowLeft") step(-1);
    else if (event.key === "ArrowRight") step(1);
    else return;
    event.preventDefault();
  }

  function closeFromOutside(event: MouseEvent): void {
    if (event.target instanceof Element && !event.target.closest("button")) dialog.close();
  }
</script>

<dialog bind:this={dialog} aria-label={image.name} {@attach open} onclose={close} onkeydown={handleKey} onclick={closeFromOutside}>
  <div class={["frame", { isFullSize }]}>
    <button type="button" class="image" aria-label={isFullSize ? "Fit to window" : "Full size"} onclick={() => (isFullSize = !isFullSize)}><img src={image.address} alt={image.name} /></button>
  </div>
  <button type="button" class="control close" aria-label="Close" onclick={() => dialog.close()}><Icon name="close" /></button>
  {#if images.length > 1}
    <button type="button" class="control previous" aria-label="Previous image" disabled={place === 0} onclick={() => step(-1)}><Icon name="left" /></button>
    <button type="button" class="control next" aria-label="Next image" disabled={place === images.length - 1} onclick={() => step(1)}><Icon name="right" /></button>
  {/if}
</dialog>

<style>
  dialog {
    position: fixed;
    inset: 0;
    width: 100%;
    max-width: none;
    height: 100dvh;
    max-height: none;
    margin: 0;
    padding: 0;
    border: 0;
    background: none;
    /* It is dark in both themes, so that nothing around the image is brighter than it. */
    color: oklch(0.95 0.004 270);

    &::backdrop {
      background: oklch(0.12 0.005 270 / 0.88);
    }
  }

  .frame {
    width: 100%;
    height: 100%;
    padding: 56px 72px;
    display: grid;
    /* An image that is larger than the window can be scrolled to its edges. */
    place-items: safe center;
    overflow: hidden;

    &.isFullSize {
      overflow: auto;
    }

    @media (width < 720px) {
      padding: 64px 12px;
    }
  }

  .image {
    max-width: 100%;
    max-height: 100%;
    min-height: 0;
    display: grid;
    cursor: zoom-in;

    .isFullSize & {
      max-width: none;
      max-height: none;
      cursor: zoom-out;
    }
  }

  img {
    display: block;
    max-width: 100%;
    max-height: calc(100dvh - 112px);
    border-radius: var(--radius-small);

    .isFullSize & {
      max-width: none;
      max-height: none;
    }

    @media (width < 720px) {
      max-height: calc(100dvh - 128px);
    }
  }

  .control {
    position: fixed;
    width: 36px;
    height: 36px;
    border-radius: var(--radius-medium);
    display: grid;
    place-items: center;
    background: oklch(0.12 0.005 270 / 0.6);
    transition: background-color 120ms var(--ease);

    &:hover:not(:disabled) {
      background: oklch(0.32 0.008 270);
    }

    &:disabled {
      opacity: 0.3;
    }

    @media (width < 720px) {
      width: 44px;
      height: 44px;
    }
  }

  .close {
    top: 12px;
    right: 16px;
  }

  .previous,
  .next {
    top: calc(50% - 18px);

    @media (width < 720px) {
      top: auto;
      bottom: 12px;
    }
  }

  .previous {
    left: 16px;
  }

  .next {
    right: 16px;
  }
</style>
