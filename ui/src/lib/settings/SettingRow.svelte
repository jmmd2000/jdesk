<script lang="ts">
  import type { Snippet } from "svelte";

  /** A name with its control or its value at the end of the row. */
  let { label, note, children }: { label: string; note?: string; children: Snippet } = $props();
</script>

<div class="row">
  <div class="name">
    {label}{#if note}<small>{note}</small>{/if}
  </div>
  <div class="value">{@render children()}</div>
</div>

<style>
  .row {
    /* On a phone a menu lines up with the row. */
    position: relative;
    min-height: 40px;
    padding: 2px 0;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    font-size: calc(13.5px * var(--text-scale));

    @media (width < 720px) {
      min-height: 48px;
      font-size: calc(15px * var(--text-scale));
    }
  }

  /* Choices side by side can't shrink, so they go under the name when the text is large. */
  .row:has(:global([role="group"])) {
    flex-wrap: wrap;
    gap: 0 8px;

    & .value {
      margin-left: auto;
    }
  }

  .name {
    flex: none;
    max-width: 80%;
  }

  small {
    display: block;
    font-size: calc(12px * var(--text-scale));
    color: var(--text-tertiary);
  }

  .value {
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 8px;
    overflow-wrap: anywhere;
    text-align: right;
    color: var(--text-secondary);

    /* The arrow of a picker ends where the other values do. */
    & > :global(.picker) {
      margin-right: -8px;

      @media (width < 720px) {
        margin-right: -10px;
      }
    }
  }
</style>
