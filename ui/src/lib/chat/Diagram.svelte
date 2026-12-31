<script lang="ts">
  import { MediaQuery } from "svelte/reactivity";
  import { drawDiagram, type Drawing } from "$lib/chats/diagram";
  import DrawnBlock from "./DrawnBlock.svelte";

  let { source }: { source: string } = $props();

  /** A wide diagram gets no smaller than this part of its size. It scrolls instead. */
  const smallest = 0.6;

  let drawing = $state.raw<Drawing | null>(null);
  let problem = $state<string | null>(null);
  const isDark = new MediaQuery("prefers-color-scheme: dark");

  $effect(() => {
    let isCurrent = true;
    drawDiagram(source, isDark.current).then(
      drawn => {
        if (!isCurrent) return;
        drawing = drawn;
        problem = null;
      },
      (error: unknown) => {
        if (isCurrent) problem = `The diagram has a fault. ${error instanceof Error ? error.message.split("\n")[0] : ""}`;
      }
    );
    return () => (isCurrent = false);
  });
</script>

<DrawnBlock {source} name="Diagram" {problem}>
  {#if drawing}
    {@const { picture, width } = drawing}
    <div role="img" aria-label="Diagram" {@attach holder => holder.replaceChildren(picture)} style:min-width="{width * smallest}px"></div>
  {/if}
</DrawnBlock>

<style>
  div {
    --mermaid-background: var(--background);
    --mermaid-fontFamily: var(--sans);
    --mermaid-mainBkg: var(--fill);
    --mermaid-primaryColor: var(--fill);
    --mermaid-primaryBorderColor: var(--text-tertiary);
    --mermaid-nodeBorder: var(--text-tertiary);
    --mermaid-nodeTextColor: var(--text);
    --mermaid-primaryTextColor: var(--text);
    --mermaid-textColor: var(--text);
    --mermaid-titleColor: var(--text);
    --mermaid-lineColor: var(--text-tertiary);
    --mermaid-edgeLabelBackground: var(--background);
    --mermaid-flowchartEdgeLabelColor: var(--text-secondary);
    --mermaid-clusterBkg: var(--background-subtle);
    --mermaid-clusterBorder: var(--border-strong);
    --mermaid-actorBorder: var(--text-tertiary);
    --mermaid-actorLineColor: var(--border-strong);
    --mermaid-signalColor: var(--text-secondary);
    --mermaid-pie1: oklch(0.72 0.12 272);
    --mermaid-pie2: oklch(0.76 0.1 185);
    --mermaid-pie3: oklch(0.8 0.12 78);
    --mermaid-pie4: oklch(0.7 0.13 25);
    --mermaid-pie5: oklch(0.74 0.1 325);
    --mermaid-pie6: oklch(0.76 0.11 145);
    --mermaid-pieOpacity: 1;
    --mermaid-pieStrokeColor: var(--background);
    --mermaid-pieOuterStrokeColor: var(--background);
    --mermaid-pieSectionTextColor: oklch(0.2 0.01 270);

    & > :global(svg) {
      display: block;
      margin-inline: auto;
      height: auto;
    }
  }
</style>
