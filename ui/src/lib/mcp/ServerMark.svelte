<script lang="ts">
  import { contentAddress } from "$lib/data/content";
  import { serverImages } from "./serverImages.svelte";
  import { markSquares, serverColour } from "./serverMark";

  interface Props {
    server: string;
    /** In pixels. */
    size: number;
    /** For a server that the chat has not used. */
    isGrey?: boolean;
  }

  let { server, size, isGrey = false }: Props = $props();

  const image = $derived(serverImages.of(server));
</script>

<!-- The name of the server is always beside it. -->
{#if image}
  <img class={{ isGrey }} src={contentAddress(image)} width={size} height={size} alt="" />
{:else}
  <svg class={{ isGrey }} width={size} height={size} viewBox="-1 -1 9 9" shape-rendering="crispEdges" aria-hidden="true" style:--colour={serverColour(server)}>
    {#each markSquares(server) as { x, y, isFaint } (`${x} ${y}`)}
      <rect {x} {y} width="1" height="1" opacity={isFaint ? 0.5 : 1} />
    {/each}
  </svg>
{/if}

<style>
  img,
  svg {
    flex: none;
    display: block;
    border-radius: var(--radius-tiny);
  }

  img {
    object-fit: cover;

    &.isGrey {
      filter: grayscale(1);
    }
  }

  svg {
    background: color-mix(in oklab, var(--colour) 16%, transparent);
    fill: var(--colour);

    &.isGrey {
      background: var(--fill);
      fill: var(--text-tertiary);
    }
  }
</style>
