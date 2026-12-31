<script lang="ts">
  import Icon from "$lib/components/Icon.svelte";
  import Markdown from "./Markdown.svelte";

  let { label, texts, startsOpen = false }: { label: string; texts: string[]; startsOpen?: boolean } = $props();

  // A click decides from then on.
  // svelte-ignore state_referenced_locally
  let isOpen = $state(startsOpen);
</script>

<button type="button" aria-expanded={isOpen} onclick={() => (isOpen = !isOpen)}>
  <span class={["arrow", { isOpen }]}><Icon name="right" size={14} /></span>{label}
</button>
{#if isOpen}
  <div>
    {#each texts as text, index (index)}<Markdown {text} />{/each}
  </div>
{/if}

<style>
  button {
    height: 26px;
    margin: 0 0 0 -2px;
    padding-right: 6px;
    border-radius: var(--radius-tiny);
    display: flex;
    align-items: center;
    gap: 4px;
    font-size: calc(14px * var(--text-scale));
    font-weight: 500;
    color: var(--text-tertiary);

    &:hover {
      color: var(--text);
    }

    @media (width < 720px) {
      height: 44px;
      margin-top: 0;
      font-size: calc(14px * var(--text-scale));
    }
  }

  .arrow {
    display: grid;
    transition: transform 160ms var(--ease);

    &.isOpen {
      transform: rotate(90deg);
    }
  }

  div {
    margin-top: 4px;
    padding-left: 14px;
    border-left: 1px solid var(--border-strong);
    font-size: calc(13px * var(--text-scale));
    color: var(--text-secondary);
  }
</style>
