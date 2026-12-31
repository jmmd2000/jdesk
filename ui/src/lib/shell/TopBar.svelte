<script lang="ts">
  import type { Snippet } from "svelte";
  import { resolve } from "$app/paths";
  import { pageTitle, waitingChats } from "$lib/chats/waiting";
  import Button from "$lib/components/Button.svelte";
  import Icon, { type IconName } from "$lib/components/Icon.svelte";
  import type { MenuItem } from "$lib/components/Menu.svelte";
  import Picker from "$lib/components/Picker.svelte";
  import { helper } from "$lib/helper.svelte";
  import { screen } from "$lib/screen.svelte";
  import ConnectionBanner from "./ConnectionBanner.svelte";
  import PanelSheet from "./PanelSheet.svelte";
  import { hidePanel, isDockShown, panelTitles, setDockOpen, showPanel, shownPanels, type DockSide, type PanelID } from "./layout";
  import { panelLayout } from "./panelLayout.svelte";

  interface Props {
    title: string;
    place?: string;
    /** Whether a phone gets the way back. */
    hasBack?: boolean;
    /** Where the way back leads. */
    back?: { address: string; label: string };
    controls?: Snippet;
    /** Beside the title on every screen, also on a phone. */
    menu?: Snippet;
  }

  let { title, place, hasBack = true, back = { address: resolve("/"), label: "Chats" }, controls, menu }: Props = $props();

  const toggles: { side: DockSide; label: string; icon: IconName }[] = [
    { side: "left", label: "Left dock", icon: "leftDock" },
    { side: "bottom", label: "Bottom dock", icon: "bottomDock" },
    { side: "right", label: "Right dock", icon: "rightDock" },
  ];

  const layout = $derived(panelLayout.current);
  /** The left dock also holds the way to the Desk, so it always has a button. */
  const usedToggles = $derived(toggles.filter(({ side }) => side === "left" || shownPanels(layout, side).length > 0));

  const panelItems: MenuItem[] = $derived(
    panelLayout.offered.map(panel => {
      const isOn = panelLayout.isShown(panel);
      return { type: "toggle", label: panelTitles[panel], isOn, toggle: () => togglePanel(panel, !isOn) };
    })
  );

  function togglePanel(panel: PanelID, isOn: boolean): void {
    if (isOn) panelLayout.ask(panel);
    panelLayout.change(current => (isOn ? showPanel(current, panel) : hidePanel(current, panel)));
  }
</script>

<svelte:head><title>{pageTitle(title, waitingChats(helper.rows.listChats()).length)}</title></svelte:head>

<header>
  <!-- eslint-disable-next-line svelte/no-navigation-without-resolve -- the address is resolved where it is made -->
  {#if hasBack}<a class="back" href={back.address} aria-label={back.label}><Icon name="left" /></a>{/if}
  <div class="names">
    <h1>{title}</h1>
    {#if place}<span>{place}</span>{/if}
  </div>
  {@render menu?.()}
  {#if screen.isPhone}
    <PanelSheet />
  {:else}
    {@render controls?.()}
    <div data-panels><Picker label="Panels" menuLabel="Panels" items={panelItems} size="medium" isAtEnd>Panels</Picker></div>
    <div class="toggles">
      {#each usedToggles as { side, label, icon } (side)}
        {@const isShown = isDockShown(layout, side)}
        <Button variant="quiet" isSquare aria-label={label} aria-pressed={isShown} onclick={() => panelLayout.change(current => setDockOpen(current, side, !isShown))}><Icon name={icon} /></Button>
      {/each}
    </div>
  {/if}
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

  /* The place is cut before the title is. */
  span {
    flex: 0 10000 auto;
    min-width: 64px;
    font-size: 13px;
    color: var(--text-tertiary);

    @media (width < 720px) {
      display: block;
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
  }
</style>
