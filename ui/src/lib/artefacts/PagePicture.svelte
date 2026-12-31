<script lang="ts">
  import { untrack } from "svelte";
  import type { Attachment } from "svelte/attachments";
  import { helper } from "$lib/helper.svelte";
  import type { ArtefactRow, ArtefactVersionRow } from "$lib/messages/rows";
  import { livePictures } from "./livePictures.svelte";

  /** A page that an agent made, drawn small, with its scripts off. It is only there while it is in view and there is room for one more. */
  let { artefact, version }: { artefact: ArtefactRow; version: ArtefactVersionRow } = $props();

  /** The width of the window that the page thinks it has. */
  const pageWidth = 640;
  const key = $props.id();

  let isInView = $state(false);
  let width = $state(0);
  let height = $state(0);
  let address = $state<string | null>(null);
  let isLoaded = $state(false);

  // The rows are new objects at each change to the chat, and only another version is another page.
  const artefactID = $derived(artefact.id);
  const position = $derived(version.position);
  const isLive = $derived(livePictures.isLive(key));
  const scale = $derived(width / pageWidth);

  const watchView: Attachment<HTMLElement> = element => {
    const observer = new IntersectionObserver(([entry]) => (isInView = entry.isIntersecting));
    observer.observe(element);
    return () => observer.disconnect();
  };

  $effect(() => {
    if (!isInView) return;
    untrack(() => livePictures.ask(key));
    return () => livePictures.leave(key);
  });

  // An address works once, so each time the page is drawn anew it needs another.
  $effect(() => {
    if (!isLive) return;
    let isWanted = true;
    helper.actions
      .openArtefact(artefactID, position)
      .then(opened => {
        if (isWanted) address = opened;
      })
      // The plain sheet under it stays.
      .catch(() => undefined);
    return () => {
      isWanted = false;
      address = null;
      isLoaded = false;
    };
  });
</script>

<!-- `inert` keeps the keys and the pointer out of the page. -->
<span inert {@attach watchView} bind:clientWidth={width} bind:clientHeight={height}>
  {#if address && scale > 0}
    <!-- The empty sandbox stops the scripts, also those of a page that may run them when it is open. -->
    <iframe
      title={artefact.path}
      sandbox=""
      referrerpolicy="no-referrer"
      src={address}
      class={{ isLoaded }}
      style:width="{pageWidth}px"
      style:height="{height / scale}px"
      style:scale
      onload={() => (isLoaded = true)}
    ></iframe>
  {/if}
</span>

<style>
  span {
    position: absolute;
    inset: 0;
    overflow: hidden;
  }

  iframe {
    display: block;
    border: 0;
    background: var(--background);
    transform-origin: 0 0;
    opacity: 0;
    transition: opacity 160ms var(--ease);

    &.isLoaded {
      opacity: 1;
    }
  }
</style>
