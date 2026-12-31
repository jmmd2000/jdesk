<script lang="ts">
  import type { Snippet } from "svelte";

  let { title, controls, children }: { title: string; controls?: Snippet; children: Snippet } = $props();
</script>

<section aria-label={title}>
  <header>
    <h2>{title}</h2>
    {@render controls?.()}
  </header>
  <div class="body">{@render children()}</div>
</section>

<style>
  section {
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
    border-top: 1px solid var(--border);

    @media (width < 720px) {
      border-top: 0;
    }
  }

  header {
    flex: none;
    height: 36px;
    padding: 0 14px 0 20px;
    display: flex;
    align-items: center;
    gap: 2px;

    @media (width < 720px) {
      height: 44px;
      padding: 0 16px;
    }
  }

  h2 {
    margin-right: 6px;
    font-size: 12px;
    font-weight: 500;
    color: var(--text-secondary);
    white-space: nowrap;

    @media (width < 720px) {
      font-size: 13px;
    }
  }

  .body {
    flex: 1;
    min-height: 0;
    padding: 0 12px 12px;
    overflow: hidden auto;

    @media (width < 720px) {
      flex: none;
      padding: 0 8px 12px;
      overflow: visible;
    }
  }
</style>
