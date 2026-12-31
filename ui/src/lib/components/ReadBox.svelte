<script lang="ts">
  import type { Snippet } from "svelte";
  import Button from "./Button.svelte";

  interface Props {
    /** What the box holds. When it changes, it has to be read again. */
    content: unknown;
    isShort?: boolean;
    /** Turns true once both the start and the end have been in view. */
    isRead?: boolean;
    children: Snippet;
  }

  /** A box that scrolls when its content is long, and says so. */
  let { content, isShort = false, isRead = $bindable(false), children }: Props = $props();

  let box: HTMLElement;
  let width = $state(0);
  let height = $state(0);
  let isLong = $state(false);
  let linesLeft = $state(0);

  function measure(): void {
    // The browser can report a scroll just after the box has gone.
    if (!box) return;
    const { lineHeight, paddingBottom } = getComputedStyle(box);
    const hiddenHeight = box.scrollHeight - box.scrollTop - box.clientHeight - parseFloat(paddingBottom);
    linesLeft = Math.max(0, Math.ceil(hiddenHeight / parseFloat(lineHeight)));
    isLong = box.scrollHeight > box.clientHeight + 1;
  }

  $effect(() => {
    void [content, width, height];
    measure();
  });

  /** Watches for the marks at both ends. New content has to be shown again from the start. */
  function watchEnds(element: HTMLElement): () => void {
    void content;
    const marks = [...element.querySelectorAll("i")];
    let unseen: Element[] = marks;
    isRead = false;
    const observer = new IntersectionObserver(
      entries => {
        const seen = entries.filter(entry => entry.isIntersecting).map(entry => entry.target);
        unseen = unseen.filter(mark => !seen.includes(mark));
        if (unseen.length === 0) isRead = true;
      },
      { threshold: 0.9 }
    );
    for (const mark of marks) observer.observe(mark);
    return () => observer.disconnect();
  }

  function showMore(): void {
    const { lineHeight } = getComputedStyle(box);
    box.scrollBy({ top: box.clientHeight - parseFloat(lineHeight) });
  }
</script>

<div class={["box", { isShort }]} bind:this={box} bind:clientWidth={width} bind:clientHeight={height} onscroll={measure} {@attach watchEnds}>
  <i></i>{@render children()}<i></i>
</div>
{#if isLong}
  <div class={["more", { isAtEnd: linesLeft === 0 }]}>
    <Button variant="quiet" isSmall onclick={showMore}>{linesLeft} more {linesLeft === 1 ? "line" : "lines"}</Button>
  </div>
{/if}

<style>
  .box {
    max-height: 40dvh;
    padding: 7px 10px;
    border: 1px solid var(--border);
    border-radius: var(--radius-small);
    background: var(--background-subtle);
    overflow: hidden auto;
    font: 500 calc(13px * var(--text-scale))/1.5 var(--mono);
    letter-spacing: 0;

    &.isShort {
      max-height: 140px;
    }

    @media (width < 720px) {
      font-size: calc(14px * var(--text-scale));
    }
  }

  /* A mark lies over the first or the last line and takes no room. */
  i {
    display: block;
    height: 1em;
    pointer-events: none;

    &:first-child {
      margin-bottom: -1em;
    }

    &:last-child {
      margin-top: -1em;
    }
  }

  .more {
    margin-top: 4px;

    /* The row keeps its room, so the buttons under it stay where they are. */
    &.isAtEnd {
      visibility: hidden;
    }
  }
</style>
