<script lang="ts">
  import type { Snippet } from "svelte";

  let { title, children, footer }: { title: string; children?: Snippet; footer?: Snippet } = $props();
</script>

<section aria-label={title}>
  <h2><i></i>{title}</h2>
  <div class="body">{@render children?.()}</div>
  {#if footer}<footer>{@render footer()}</footer>{/if}
</section>

<style>
  section {
    border: 1px solid var(--border);
    border-radius: var(--radius-large);
    background: var(--background);
    overflow: hidden;
  }

  h2 {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 12px 14px 0;
    font-size: calc(13px * var(--text-scale));
    font-weight: 600;

    @media (width < 720px) {
      font-size: calc(14px * var(--text-scale));
    }
  }

  i {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--warning);
  }

  .body {
    padding: 4px 14px 12px;
    font-size: calc(13px * var(--text-scale));
    color: var(--text-secondary);
    overflow-wrap: anywhere;
  }

  footer {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: 8px;
    padding: 10px 14px;
    border-top: 1px solid var(--border);
    background: var(--background-subtle);
  }
</style>
