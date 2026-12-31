<script lang="ts">
  import type { Snippet } from "svelte";
  import Icon from "$lib/components/Icon.svelte";
  import { screen } from "$lib/screen.svelte";
  import PanelHandle from "./PanelHandle.svelte";
  import { panelTitles, type PanelID } from "./layout";
  import { panelDrag } from "./panelDrag.svelte";
  import { panelLayout } from "./panelLayout.svelte";

  interface Props {
    panel: PanelID;
    /** A short fact beside the title, such as a count. */
    note?: string | number;
    /** The panel gives up height when its dock is full, and scrolls by itself. */
    canShrink?: boolean;
    /** The panel takes the height that is left in its dock. */
    isWide?: boolean;
    controls?: Snippet;
    children: Snippet;
  }

  let { panel, note, canShrink = false, isWide = false, controls, children }: Props = $props();

  const title = $derived(panelTitles[panel]);
  /** The chat list is a phone's first screen, so it stays open there. */
  const isFixed = $derived(screen.isPhone && panel === "chats");
  const isFolded = $derived(!isFixed && panelLayout.isFolded(panel));

  /** The arrow does the same for the keys. */
  function handleHeaderClick(event: MouseEvent): void {
    const isOnControl = event.target instanceof Element && event.target.closest("button, a, [role=menu]") !== null;
    if (!isFixed && !isOnControl) panelLayout.setFolded(panel, !isFolded);
  }

  const isLifted = $derived(panelDrag.lifted?.panel === panel);
</script>

<section aria-label={title} data-panel={panel} class={{ canShrink, isWide, isFixed, isFolded, isLifted, hasLanded: panelLayout.landed === panel }}>
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <header onclick={handleHeaderClick} {@attach panelDrag.handle(panel)}>
    <h2>{title}</h2>
    {#if note !== undefined}<span class="note">{note}</span>{/if}
    <span class="controls">{@render controls?.()}</span>
    {#if !isFixed}
      <PanelHandle {panel} />
      <button type="button" class="fold" aria-expanded={!isFolded} aria-label={title} onclick={() => panelLayout.setFolded(panel, !isFolded)}>
        <Icon name="down" size={14} />
      </button>
    {/if}
  </header>
  {#if !isFolded}<div class="body">{@render children()}</div>{/if}
</section>

<style>
  section {
    flex: none;
    display: flex;
    flex-direction: column;
    min-width: 0;
    padding-top: 12px;

    &.canShrink {
      flex: 0 1 auto;
      min-height: 160px;
    }

    &.canShrink.isFolded {
      flex: none;
      min-height: 0;
    }

    &.isWide {
      flex: 1 0 0;
      min-height: min(480px, 100%);
    }

    &.isWide.isFolded {
      flex: none;
      min-height: 0;
    }

    &.hasLanded {
      animation: land 220ms var(--ease);
    }

    &.isLifted {
      opacity: 0.4;

      & .body {
        visibility: hidden;
      }
    }
  }

  header {
    flex: none;
    height: 36px;
    padding: 0 14px 0 20px;
    display: flex;
    align-items: center;
    gap: 2px;
    cursor: pointer;
    user-select: none;

    @media (width < 720px) {
      height: 44px;
      padding: 0 2px 0 16px;
      cursor: default;
    }
  }

  .isFixed header {
    padding-right: 16px;
  }

  h2 {
    min-width: 0;
    margin-right: 6px;
    font-size: 14px;
    font-weight: 600;
    letter-spacing: -0.012em;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .note {
    min-width: 0;
    font-size: 12px;
    font-variant-numeric: tabular-nums;
    color: var(--text-tertiary);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  @media (width < 720px) {
    h2 {
      font-size: 16px;
    }

    .note {
      font-size: 13px;
    }
  }

  .controls {
    flex: 1;
    display: flex;
    align-items: center;
  }

  .fold {
    flex: none;
    width: 24px;
    height: 24px;
    border-radius: var(--radius-tiny);
    display: grid;
    place-items: center;
    color: var(--text-tertiary);
    transition:
      background-color 120ms var(--ease),
      color 120ms var(--ease);

    & :global(svg) {
      transition: transform 160ms var(--ease);
    }

    &[aria-expanded="false"] :global(svg) {
      transform: rotate(-90deg);
    }

    &:hover {
      background: var(--fill);
      color: var(--text);
    }

    @media (width < 720px) {
      width: 44px;
      height: 44px;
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

  @keyframes land {
    from {
      opacity: 0;
      transform: translateY(4px);
    }
  }
</style>
