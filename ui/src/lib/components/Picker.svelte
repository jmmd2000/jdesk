<script lang="ts">
  import type { Snippet } from "svelte";
  import Icon from "./Icon.svelte";
  import Menu, { type MenuItem } from "./Menu.svelte";

  interface Props {
    /** What the button does, for a screen reader. */
    label: string;
    menuLabel: string;
    items: MenuItem[];
    side?: "below" | "above";
    /** `icon` is a square that holds one icon, with no arrow beside it. */
    size?: "small" | "medium" | "icon";
    isWide?: boolean;
    isAtEnd?: boolean;
    children: Snippet;
  }

  /** A button that shows the current choice and opens a menu of the others. */
  let { label, menuLabel, items, side, size = "small", isWide, isAtEnd, children }: Props = $props();

  let isOpen = $state(false);
  let button: HTMLButtonElement;

  function close(): void {
    isOpen = false;
    button.focus();
  }

  function closeFromOutside(event: PointerEvent): void {
    const isInside = event.target instanceof Node && button.parentElement?.contains(event.target);
    if (!isInside) isOpen = false;
  }
</script>

<!-- A press in a frame is not told to this page. It only takes the focus. -->
<svelte:window onpointerdown={closeFromOutside} onblur={() => (isOpen = false)} />

<div class={["picker", size]}>
  <button type="button" aria-haspopup="menu" aria-expanded={isOpen} aria-label={label} bind:this={button} onclick={() => (isOpen = !isOpen)}>
    {@render children()}{#if size !== "icon"}<Icon name="down" size={14} />{/if}
  </button>
  {#if isOpen}<Menu label={menuLabel} {items} {side} {isWide} {isAtEnd} {close} />{/if}
</div>

<style>
  .picker {
    position: relative;

    & > button {
      height: 24px;
      padding: 0 4px 0 6px;
      border-radius: var(--radius-tiny);
      display: flex;
      align-items: center;
      gap: 4px;
      font-size: calc(12px * var(--text-scale));
      font-weight: 500;
      white-space: nowrap;
      transition: background-color 120ms var(--ease);

      & :global(svg) {
        color: var(--text-tertiary);
      }

      &:hover,
      &[aria-expanded="true"] {
        background: var(--fill);
      }

      @media (width < 720px) {
        height: 44px;
        padding: 0 8px;
        font-size: calc(13px * var(--text-scale));
      }
    }

    &.icon > button {
      width: 28px;
      height: 28px;
      padding: 0;
      border-radius: var(--radius-small);
      justify-content: center;

      @media (width < 720px) {
        width: 44px;
        height: 44px;
      }
    }

    /* On a phone the menu sits over the whole row, because a button near the edge has no room for it. */
    &.medium {
      min-width: 0;

      @media (width < 720px) {
        position: static;
      }
    }

    &.medium > button {
      max-width: 100%;
      height: 26px;
      padding: 0 8px;
      border-radius: var(--radius-small);
      gap: 6px;
      font-size: calc(13px * var(--text-scale));
      color: var(--text-secondary);

      @media (width < 720px) {
        height: 44px;
        padding: 0 10px;
      }
    }
  }
</style>
