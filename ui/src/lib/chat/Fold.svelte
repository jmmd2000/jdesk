<script lang="ts">
  import Icon from "$lib/components/Icon.svelte";
  import Markdown from "./Markdown.svelte";

  let { label, texts }: { label: string; texts: string[] } = $props();

  let isOpen = $state(false);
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
    height: 24px;
    margin: 4px 0 0 -2px;
    padding-right: 6px;
    border-radius: var(--radius-tiny);
    display: flex;
    align-items: center;
    gap: 4px;
    font-size: 12px;
    font-weight: 500;
    color: var(--text-tertiary);

    &:hover {
      color: var(--text);
    }

    @media (width < 720px) {
      height: 44px;
      margin-top: 0;
      font-size: 13px;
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
    font-size: 13px;
    color: var(--text-secondary);
  }
</style>
