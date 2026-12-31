<script lang="ts">
  import type { HTMLButtonAttributes } from "svelte/elements";

  interface Props extends HTMLButtonAttributes {
    /** The primary button is the one that is expected. A quiet button has no border until the pointer is on it. */
    variant?: "plain" | "primary" | "quiet";
    /** As wide as it is high, for a button that holds one icon. */
    isSquare?: boolean;
    /** For a button in the header of a panel. */
    isSmall?: boolean;
  }

  let { variant = "plain", isSquare = false, isSmall = false, children, ...attributes }: Props = $props();
</script>

<button type="button" class={[variant, { square: isSquare, small: isSmall }]} {...attributes}>{@render children?.()}</button>

<style>
  button {
    flex: none;
    height: 28px;
    padding: 0 10px;
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-small);
    background: var(--background);
    box-shadow: var(--shadow-small);
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: calc(13px * var(--text-scale));
    font-weight: 500;
    white-space: nowrap;
    transition:
      background-color 120ms var(--ease),
      border-color 120ms var(--ease),
      transform 80ms var(--ease),
      box-shadow 80ms var(--ease);

    & :global(svg) {
      color: var(--text-tertiary);
    }

    &:hover:not(:disabled, [aria-disabled="true"]) {
      border-color: var(--text-tertiary);
    }

    &:active:not(:disabled, [aria-disabled="true"]) {
      transform: translateY(1px);
      box-shadow: none;
    }

    &:is(:disabled, [aria-disabled="true"]) {
      cursor: default;
      opacity: 0.5;
    }

    &.primary {
      border-color: transparent;
      background: var(--primary);
      color: var(--on-primary);

      & :global(svg) {
        color: inherit;
      }

      &:hover:not(:disabled, [aria-disabled="true"]) {
        border-color: transparent;
      }
    }

    &.quiet {
      border-color: transparent;
      box-shadow: none;
      background: none;
      color: var(--text-secondary);

      &:hover:not(:disabled, [aria-disabled="true"]) {
        background: var(--fill);
        color: var(--text);
      }
    }

    &.square {
      width: 28px;
      padding: 0;
      justify-content: center;
    }

    &.small {
      height: 24px;
      padding: 0 8px;
      font-size: calc(12px * var(--text-scale));
    }

    @media (width < 720px) {
      height: 44px;
      padding: 0 14px;
      border-radius: var(--radius-medium);
      font-size: calc(14px * var(--text-scale));

      &.square {
        width: 44px;
      }

      &.small {
        height: 36px;
        padding: 0 12px;
        font-size: calc(13px * var(--text-scale));
      }
    }
  }
</style>
