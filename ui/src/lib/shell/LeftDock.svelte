<script lang="ts">
  import { goto } from "$app/navigation";
  import { resolve } from "$app/paths";
  import { page } from "$app/state";
  import { waitingChats } from "$lib/chats/waiting";
  import Badge from "$lib/components/Badge.svelte";
  import Button from "$lib/components/Button.svelte";
  import Icon from "$lib/components/Icon.svelte";
  import Logo from "$lib/components/Logo.svelte";
  import { helper } from "$lib/helper.svelte";
  import { screen } from "$lib/screen.svelte";
  import { isShortcut, shortcutLabel } from "$lib/shortcuts";
  import ConnectionBanner from "./ConnectionBanner.svelte";
  import DockPanels from "./DockPanels.svelte";
  import PanelView from "./PanelView.svelte";
  import { panelDrag } from "./panelDrag.svelte";
  import { panelLayout } from "./panelLayout.svelte";

  const waitingCount = $derived(waitingChats(helper.rows.listChats()).length);

  function handleKey(event: KeyboardEvent): void {
    if (!isShortcut(event, "search")) return;
    event.preventDefault();
    // The page itself goes to its field when it is open already.
    if (page.route.id !== "/search") void goto(resolve("/search"));
  }
</script>

<svelte:window onkeydown={handleKey} />

<nav aria-label="Left dock" class={{ isTarget: panelDrag.lifted }} data-dock="left">
  <div class="brand">
    <Logo /><b>jdesk</b>
    <Button isSquare aria-label="New chat" onclick={() => goto(resolve("/new"))}><Icon name="plus" /></Button>
  </div>
  <div class="banner"><ConnectionBanner /></div>
  <a href={resolve("/search")} aria-current={page.route.id === "/search" ? "page" : undefined}><Icon name="search" />Search<kbd>{shortcutLabel("search")}</kbd></a>
  <a href={resolve("/desk")} aria-current={page.route.id === "/desk" || page.route.id === "/" ? "page" : undefined}>
    <Icon name="desk" />Desk
    {#if waitingCount > 0}<Badge needsAnswer>{waitingCount}</Badge>{/if}
  </a>
  <a href={resolve("/artefacts")} aria-current={page.route.id === "/artefacts" ? "page" : undefined}><Icon name="picture" />Artefacts</a>
  {#if helper.offers("archive")}
    <a href={resolve("/archive")} aria-current={page.route.id === "/archive" ? "page" : undefined}><Icon name="archive" />Archive</a>
  {/if}
  {#if helper.offers("settings")}
    <a href={resolve("/settings")} aria-current={page.route.id === "/settings" ? "page" : undefined}><Icon name="sliders" />Settings</a>
  {/if}
  {#if screen.isPhone}
    <PanelView panel="chats" />
  {:else if panelLayout.isLoaded}
    <DockPanels side="left" />
  {/if}
</nav>

<style>
  nav {
    width: var(--left-dock-width);
    min-height: 0;
    display: flex;
    flex-direction: column;
    border-right: 1px solid var(--border);
    background: var(--background-subtle);
    overflow: hidden auto;
    transition: background-color 160ms var(--ease);

    &.isTarget {
      background: color-mix(in oklch, var(--accent) 5%, var(--background-subtle));
    }

    @media (width < 720px) {
      width: auto;
      border-right: 0;
      background: var(--background);
    }
  }

  .brand {
    flex: none;
    height: 28px;
    margin: 12px 12px 12px 20px;
    display: flex;
    align-items: center;
    gap: 8px;

    & b {
      margin-right: auto;
      font-size: calc(14px * var(--text-scale));
      font-weight: 600;
      letter-spacing: -0.012em;
    }

    @media (width < 720px) {
      position: sticky;
      z-index: 1;
      top: 0;
      height: 56px;
      margin: 0;
      padding: 0 16px;
      border-bottom: 1px solid var(--border);
      background: var(--background);

      & b {
        font-size: calc(16px * var(--text-scale));
      }
    }
  }

  .banner {
    display: none;

    @media (width < 720px) {
      display: block;
    }
  }

  kbd {
    margin-left: auto;
    font: 400 calc(11.5px * var(--text-scale))/1 var(--mono);
    letter-spacing: 0;
    color: var(--text-tertiary);
    white-space: nowrap;

    @media (width < 720px) {
      display: none;
    }
  }

  a {
    flex: none;
    height: calc(32px * var(--text-scale) - var(--row-tightening));
    margin: 0 12px 8px;
    padding: 0 8px;
    border-radius: var(--radius-small);
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: calc(13.5px * var(--text-scale));
    font-weight: 500;
    text-decoration: none;

    & > :global(svg) {
      color: var(--text-tertiary);
    }

    & > :global(.badge) {
      margin-left: auto;
    }

    &:has(+ a) {
      margin-bottom: 2px;
    }

    &:hover,
    &[aria-current="page"] {
      background: var(--fill);
    }

    @media (width < 720px) {
      height: 44px;
      margin: 0 8px;
      font-size: calc(15px * var(--text-scale));

      &[aria-current="page"] {
        background: none;
      }
    }
  }
</style>
