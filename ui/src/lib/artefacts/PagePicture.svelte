<script lang="ts">
  import type { Attachment } from "svelte/attachments";
  import { readContentText } from "$lib/data/content";
  import { helper } from "$lib/helper.svelte";
  import type { ArtefactRow, ArtefactVersionRow } from "$lib/messages/rows";
  import { themeChoice } from "$lib/theme.svelte";

  /** A page that an agent made, drawn near the viewport with scripts off. */
  let { artefact, version }: { artefact: ArtefactRow; version: ArtefactVersionRow } = $props();

  /** The width of the window that the page thinks it has. */
  const pageWidth = 480;

  let isInView = $state(false);
  let width = $state(0);
  let height = $state(0);
  let address = $state<string | null>(null);
  let isLoaded = $state(false);

  // The rows are new objects at each change to the chat, and only another version is another page.
  const artefactID = $derived(artefact.id);
  const position = $derived(version.position);
  const hash = $derived(version.content_hash);
  const scale = $derived(width / pageWidth);

  const watchView: Attachment<HTMLElement> = element => {
    const observer = new IntersectionObserver(([entry]) => (isInView = entry.isIntersecting), { rootMargin: "120px" });
    observer.observe(element);
    return () => observer.disconnect();
  };

  const sizeFrame: Attachment<HTMLIFrameElement> = frame => {
    frame.style.width = `${pageWidth}px`;
    $effect(() => {
      frame.style.height = `${height / scale}px`;
      frame.style.scale = String(scale);
    });
  };

  // An address works once, so each time the page is drawn anew it needs another.
  $effect(() => {
    if (!isInView) return;
    let isWanted = true;
    const id = artefactID;
    const number = position;
    readContentText(hash)
      .then(text => (isWanted && hasStaticContent(text) ? helper.actions.openArtefact(id, number) : null))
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
  /** Looks for content that can show with scripts off, without parsing the page into a document. */
  function hasStaticContent(source: string): boolean {
    const markup = source.replace(/<!--[\s\S]*?(?:-->|$)|<(script|style|title|template|head)\b[^>]*>[\s\S]*?(?:<\/\1\s*>|$)/gi, "");
    if (/<(?:img|svg|input|video|audio|hr)\b/i.test(markup)) return true;
    return (
      markup
        .replace(/<[^<>]*>/g, "")
        .replace(/&(?:nbsp|#160|#xA0);/gi, "")
        .trim() !== ""
    );
  }
</script>

<!-- `inert` keeps the keys and the pointer out of the page. -->
<span inert {@attach watchView} bind:clientWidth={width} bind:clientHeight={height}>
  {#if address && scale > 0}
    <!-- The empty sandbox stops the scripts, also those of a page that may run them when it is open. -->
    <iframe title={artefact.path} sandbox="" referrerpolicy="no-referrer" src={address} class={{ isLoaded, dark: themeChoice.isDark }} {@attach sizeFrame} onload={() => (isLoaded = true)}></iframe>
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
    color-scheme: light;

    &.dark {
      color-scheme: dark;
    }
    opacity: 0;
    transition: opacity 160ms var(--ease);

    &.isLoaded {
      opacity: 1;
    }
  }
</style>
