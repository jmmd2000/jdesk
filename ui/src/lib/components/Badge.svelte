<script lang="ts">
  import type { Snippet } from "svelte";

  /** `needsAnswer` adds a dot, for something that waits for the person using the app. */
  let { needsAnswer = false, children }: { needsAnswer?: boolean; children: Snippet } = $props();
</script>

<span class={["badge", { needsAnswer }]}>
  {#if needsAnswer}<i></i>{/if}{@render children()}
</span>

<style>
  .badge {
    height: 20px;
    padding: 0 6px;
    border: 1px solid var(--border);
    border-radius: var(--radius-tiny);
    background: var(--background);
    display: inline-flex;
    align-items: center;
    gap: 5px;
    font-size: 12px;
    font-weight: 500;
    font-variant-numeric: tabular-nums;
    color: var(--text-secondary);
    white-space: nowrap;

    &.needsAnswer {
      color: var(--text);
    }

    @media (width < 720px) {
      height: 24px;
      font-size: 13px;
    }
  }

  i {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--accent);
  }
</style>
