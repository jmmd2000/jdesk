<script lang="ts">
  import Icon from "$lib/components/Icon.svelte";
  import { contentAddress } from "$lib/data/content";
  import type { ArtefactRow, ArtefactVersionRow } from "$lib/messages/rows";
  import { chooseDisplay, pagePictureLimit } from "./display";
  import PagePicture from "./PagePicture.svelte";

  /** A small picture of an image or a page, and a plain sheet for anything else. */
  let { artefact, version }: { artefact: ArtefactRow; version: ArtefactVersionRow } = $props();

  const display = $derived(chooseDisplay(artefact.kind, version.size));
</script>

<span class={["thumb", { hasPicture: display === "image" }]}>
  {#if display === "image"}
    <img src={contentAddress(version.content_hash)} alt="" loading="lazy" />
  {:else if display === "download" || display === "empty"}
    <span class="icon"><Icon name="file" /></span>
  {:else}
    <i></i><i></i><i></i><i></i>
    {#if display === "page" && version.size <= pagePictureLimit}{#key version.id}<PagePicture {artefact} {version} />{/key}{/if}
  {/if}
</span>

<style>
  .thumb {
    position: relative;
    height: 100%;
    padding: 7px;
    border: 1px solid var(--border);
    border-radius: var(--radius-small);
    background: var(--background);
    display: grid;
    gap: 3px;
    align-content: start;
    overflow: hidden;
  }

  .hasPicture {
    padding: 0;
    grid-template: minmax(0, 1fr) / minmax(0, 1fr);
    align-content: stretch;
  }

  img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  .icon {
    margin: auto;
    color: var(--text-tertiary);
  }

  .thumb:has(.icon) {
    align-content: center;
  }

  i {
    height: 3px;
    border-radius: 2px;
    background: var(--fill);

    &:first-child {
      width: 40%;
      background: var(--text-tertiary);
    }
  }
</style>
