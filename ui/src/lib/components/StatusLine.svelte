<script lang="ts">
  import type { Snippet } from "svelte";

  interface Props {
    title: string;
    children?: Snippet;
    action?: Snippet;
    /** The line is under what it is about, in place of over it. */
    isAtFoot?: boolean;
  }

  /** A line about the state of what is below it, with a button for what can be done. */
  let { title, children, action, isAtFoot = false }: Props = $props();
</script>

<div role="status" class={{ isAtFoot }}>
  <p><b>{title}</b> {@render children?.()}</p>
  {@render action?.()}
</div>

<style>
  div {
    flex: none;
    min-height: 40px;
    padding: 5px 24px;
    border-bottom: 1px solid var(--border);
    background: var(--background-subtle);
    display: flex;
    align-items: center;
    gap: 12px;
    font-size: calc(13px * var(--text-scale));

    @media (width < 720px) {
      padding: 5px 16px;
    }

    &.isAtFoot {
      padding: 5px 12px 5px 16px;
      border-top: 1px solid var(--border);
      border-bottom: 0;
    }
  }

  p {
    flex: 1;
    min-width: 0;
    color: var(--text-secondary);
  }

  b {
    font-weight: 500;
    color: var(--text);
  }
</style>
