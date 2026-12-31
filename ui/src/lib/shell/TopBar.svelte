<script lang="ts">
  import { resolve } from "$app/paths";
  import { pageTitle, waitingChats } from "$lib/chats/waiting";
  import Button from "$lib/components/Button.svelte";
  import Icon, { type IconName } from "$lib/components/Icon.svelte";
  import { helper } from "$lib/helper.svelte";
  import ConnectionBanner from "./ConnectionBanner.svelte";
  import { docks, type DockSide } from "./docks.svelte";

  /** `hasBack` shows the way back to the chat list on a phone. */
  let { title, place, hasBack = true }: { title: string; place?: string; hasBack?: boolean } = $props();

  const toggles: { side: DockSide; label: string; icon: IconName }[] = [
    { side: "left", label: "Left dock", icon: "leftDock" },
    { side: "bottom", label: "Bottom dock", icon: "bottomDock" },
    { side: "right", label: "Right dock", icon: "rightDock" },
  ];
</script>

<svelte:head><title>{pageTitle(title, waitingChats(helper.rows.listChats()).length)}</title></svelte:head>

<header>
  {#if hasBack}<a class="back" href={resolve("/")} aria-label="Chats"><Icon name="left" /></a>{/if}
  <div class="names">
    <h1>{title}</h1>
    {#if place}<span>{place}</span>{/if}
  </div>
  <div class="toggles">
    {#each toggles as { side, label, icon } (side)}
      <Button variant="quiet" isSquare aria-label={label} aria-pressed={docks[side].isOpen} onclick={() => (docks[side].isOpen = !docks[side].isOpen)}><Icon name={icon} /></Button>
    {/each}
  </div>
</header>
<ConnectionBanner />

<style>
  header {
    flex: none;
    height: 52px;
    padding: 0 24px;
    border-bottom: 1px solid var(--border);
    display: flex;
    align-items: center;
    gap: 8px;

    @media (width < 720px) {
      height: 56px;
      padding: 0 16px;
      gap: 4px;
    }
  }

  .names {
    min-width: 0;
    margin-right: auto;
    display: flex;
    align-items: baseline;
    gap: 12px;

    @media (width < 720px) {
      display: block;
      line-height: 1.3;
    }
  }

  h1,
  span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  h1 {
    font-size: 15px;
    font-weight: 600;
    letter-spacing: -0.012em;

    @media (width < 720px) {
      font-size: 16px;
    }
  }

  span {
    flex: none;
    max-width: 50%;
    font-size: 13px;
    color: var(--text-tertiary);

    @media (width < 720px) {
      display: block;
      max-width: none;
    }
  }

  .back {
    display: none;

    @media (width < 720px) {
      flex: none;
      width: 44px;
      height: 44px;
      margin-left: -14px;
      display: grid;
      place-items: center;
      color: var(--text-secondary);
    }
  }

  .toggles {
    display: flex;
    gap: 8px;

    @media (width < 720px) {
      display: none;
    }
  }
</style>
