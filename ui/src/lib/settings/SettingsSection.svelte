<script lang="ts">
  import type { Snippet } from "svelte";

  let { title, note, action, children }: { title: string; note?: string; action?: Snippet; children?: Snippet } = $props();
</script>

<section aria-label={title}>
  <header>
    <div>
      <h2>{title}</h2>
      {#if note}<p>{note}</p>{/if}
    </div>
    {@render action?.()}
  </header>
  {@render children?.()}
</section>

<style>
  header {
    min-height: 28px;
    margin-bottom: 8px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
  }

  h2 {
    font-size: calc(15px * var(--text-scale));
    font-weight: 600;
    letter-spacing: -0.012em;

    @media (width < 720px) {
      font-size: calc(16px * var(--text-scale));
    }
  }

  p {
    font-size: calc(13px * var(--text-scale));
    color: var(--text-tertiary);
  }
</style>
