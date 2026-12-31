<script lang="ts">
  import type { Snippet } from "svelte";

  interface Props {
    label: string;
    /** Without the accent, for a place where every card asks something. */
    isPlain?: boolean;
    header: Snippet;
    children: Snippet;
    footer: Snippet;
  }

  /** A card that waits for an answer, with the buttons at its foot. */
  let { label, isPlain = false, header, children, footer }: Props = $props();
</script>

<section class={{ isPlain }} aria-label={label}>
  <header>
    {#if !isPlain}<i></i>{/if}{@render header()}
  </header>
  <div class="body">{@render children()}</div>
  <footer>{@render footer()}</footer>
</section>

<style>
  section {
    border: 1px solid var(--accent);
    border-radius: var(--radius-large);
    background: var(--background);
    box-shadow: 0 0 0 3px var(--accent-ring);
    display: flex;
    flex-direction: column;
    overflow: hidden;

    &.isPlain {
      border-color: var(--border);
      box-shadow: var(--shadow-small);
    }
  }

  header {
    padding: 12px 14px 0;
    display: flex;
    align-items: baseline;
    gap: 8px;
    font-size: 13.5px;

    & > :global(h3) {
      min-width: 0;
      font-size: inherit;
      font-weight: 600;
      white-space: pre-wrap;
      overflow-wrap: anywhere;
    }

    @media (width < 720px) {
      font-size: 14px;
    }
  }

  i {
    flex: none;
    align-self: center;
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--accent);
  }

  .body {
    padding: 8px 14px 12px;
  }

  footer {
    margin-top: auto;
    padding: 10px 14px;
    border-top: 1px solid var(--border);
    background: var(--background-subtle);
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: 8px;
  }
</style>
