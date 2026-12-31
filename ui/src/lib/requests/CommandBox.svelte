<script lang="ts">
  import Button from "$lib/components/Button.svelte";

  /** `isRead` turns true once both the start and the end of the text have been in view. */
  let { text, isShort, isRead = $bindable(false) }: { text: string; isShort: boolean; isRead?: boolean } = $props();

  let box: HTMLElement;
  let width = $state(0);
  let height = $state(0);
  let isLong = $state(false);
  let linesLeft = $state(0);

  function measure(): void {
    const { lineHeight, paddingBottom } = getComputedStyle(box);
    const hiddenHeight = box.scrollHeight - box.scrollTop - box.clientHeight - parseFloat(paddingBottom);
    linesLeft = Math.max(0, Math.ceil(hiddenHeight / parseFloat(lineHeight)));
    isLong = box.scrollHeight > box.clientHeight + 1;
  }

  $effect(() => {
    void [text, width, height];
    measure();
  });

  /** Watches for the marks at both ends. A new text has to be shown again from the start. */
  function watchEnds(element: HTMLElement): () => void {
    void text;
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

<pre class={{ isShort }} bind:this={box} bind:clientWidth={width} bind:clientHeight={height} onscroll={measure} {@attach watchEnds}><i></i>{text}<i></i></pre>
{#if isLong}
  <div class={{ isAtEnd: linesLeft === 0 }}>
    <Button variant="quiet" isSmall onclick={showMore}>{linesLeft} more {linesLeft === 1 ? "line" : "lines"}</Button>
  </div>
{/if}

<style>
  pre {
    max-height: 40dvh;
    padding: 7px 10px;
    border: 1px solid var(--border);
    border-radius: var(--radius-small);
    background: var(--background-subtle);
    overflow: hidden auto;
    font: 500 13px/1.5 var(--mono);
    letter-spacing: 0;
    white-space: pre-wrap;
    overflow-wrap: anywhere;

    &.isShort {
      max-height: 140px;
    }

    @media (width < 720px) {
      font-size: 14px;
    }
  }

  /* A mark is as high as its line and takes no room in it. */
  i {
    display: inline-block;
    width: 1px;
    height: 1em;
    margin-right: -1px;
    vertical-align: text-bottom;
  }

  div {
    margin-top: 4px;

    /* The row keeps its room, so the buttons under it stay where they are. */
    &.isAtEnd {
      visibility: hidden;
    }
  }
</style>
