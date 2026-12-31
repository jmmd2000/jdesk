<script lang="ts">
  import { panelDrag } from "./panelDrag.svelte";
</script>

<!-- The picture of a panel that is being moved. -->
{#if panelDrag.lifted}
  {@const { picture, width, left, top } = panelDrag.lifted}
  <div aria-hidden="true" inert style:width="{width}px" style:left="{left}px" style:top="{top}px" {@attach element => element.replaceChildren(picture)}></div>
{/if}

<style>
  div {
    position: fixed;
    z-index: 6;
    max-width: 328px;
    max-height: 320px;
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-large);
    background: var(--background);
    box-shadow: var(--shadow-large);
    transform: rotate(-1deg);
    overflow: hidden;
    pointer-events: none;

    & > :global(section) {
      border: 0;
    }
  }
</style>
