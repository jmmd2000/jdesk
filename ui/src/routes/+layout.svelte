<script lang="ts">
  import "@fontsource-variable/inter/wght.css";
  import "@fontsource-variable/inter/wght-italic.css";
  import "@fontsource-variable/geist-mono/wght.css";
  import "$lib/styles/tokens.css";
  import "$lib/styles/base.css";
  import "$lib/styles/codeBlocks.css";
  import { onMount } from "svelte";
  import { beforeNavigate, goto, onNavigate } from "$app/navigation";
  import { resolve } from "$app/paths";
  import { page } from "$app/state";
  import DeleteDialog from "$lib/archive/DeleteDialog.svelte";
  import RenameDialog from "$lib/archive/RenameDialog.svelte";
  import ArtefactColumn from "$lib/artefacts/ArtefactColumn.svelte";
  import { artefactMotion } from "$lib/artefacts/artefactMotion.svelte";
  import { helper } from "$lib/helper.svelte";
  import { screen } from "$lib/screen.svelte";
  import { waitingChats } from "$lib/chats/waiting";
  import { showAppBadge } from "$lib/shell/appBadge";
  import { loadChatContent } from "$lib/shell/chatContent.svelte";
  import { readAskedPlace } from "$lib/shell/askedPlace";
  import ColumnEdge from "$lib/shell/ColumnEdge.svelte";
  import Dock from "$lib/shell/Dock.svelte";
  import EmptyMain from "$lib/shell/EmptyMain.svelte";
  import { finishedTurns } from "$lib/shell/finishedTurns.svelte";
  import LeftDock from "$lib/shell/LeftDock.svelte";
  import LiftedPanel from "$lib/shell/LiftedPanel.svelte";
  import { serverImages } from "$lib/mcp/serverImages.svelte";
  import { lookedAt } from "$lib/shell/lookedAt.svelte";
  import NotConnected from "$lib/shell/NotConnected.svelte";
  import { loadOtherBuild, lookForOtherBuild } from "$lib/shell/otherBuild";
  import PassingMessage from "$lib/shell/PassingMessage.svelte";
  import Shortcuts from "$lib/shell/Shortcuts.svelte";
  import type { DockSide } from "$lib/shell/layout";
  import { panelDrag } from "$lib/shell/panelDrag.svelte";
  import { panelLayout } from "$lib/shell/panelLayout.svelte";
  import { helperSettings } from "$lib/settings/savedSettings.svelte";
  import { summaryWork } from "$lib/summaries/summaryWork.svelte";
  import { showTabIcon } from "$lib/shell/tabIcon";
  import TopBar from "$lib/shell/TopBar.svelte";

  let { children } = $props();

  const isRefused = $derived(helper.status === "outdated" || helper.status === "signedOut");
  const isBlocked = $derived(isRefused || (helper.status === "unreachable" && helper.rows.listChats().length === 0));
  /** A phone has room for the chat list or the main area, not both. */
  const isListOnPhone = $derived(page.route.id === "/" && !isBlocked);

  const waitingCount = $derived(waitingChats(helper.rows.listChats()).length);

  $effect(() => showAppBadge(waitingCount));
  $effect(() => showTabIcon(waitingCount > 0));

  // A phone asks for it when its panels are opened.
  $effect(() => {
    if (!screen.isPhone) loadChatContent();
  });

  $effect(() => {
    if (helper.settingsVersion > 0 && helper.offers("settings")) void helperSettings.load();
  });

  $effect(() => {
    if (helper.settingsVersion > 0 && helper.offers("serverImages")) void serverImages.load();
  });

  $effect(() => {
    if (helper.summariesVersion > 0 && helper.offers("summaries")) void summaryWork.load();
  });

  $effect(() => finishedTurns.follow(helper.rows.listChats(), page.params.id));

  const lookedAtID = $derived(lookedAt.chatID);

  $effect(() => {
    if (helper.readyConnection === 0 || !helper.offers("alerts")) return;
    // A connection that is lost has nothing on screen, and the next one is told again.
    helper.actions.tellLookedAt(lookedAtID).catch(() => undefined);
  });

  $effect(() => {
    const asked = readAskedPlace(page.url.hash);
    if (!asked) return;
    void goto(asked.chatID === null ? resolve("/desk") : resolve("/chat/[id]", { id: asked.chatID }), { replaceState: true });
  });

  // Another build comes with a new start of the helper.
  $effect(() => {
    if (helper.readyConnection > 1 || helper.status === "outdated") void lookForOtherBuild(helper.status === "outdated");
  });

  beforeNavigate(loadOtherBuild);
  onNavigate(navigation => artefactMotion.follow(navigation));

  /** While a panel is being moved, every dock is open to take it. */
  function isShown(side: DockSide): boolean {
    return panelDrag.lifted !== null || panelLayout.isDockInView(side);
  }

  onMount(() => {
    helper.start();
    return () => helper.stop();
  });
</script>

<div class={["shell", { isListOnPhone }]} style:--left-dock-width="{panelLayout.widths.left}px" style:--side-width="{panelLayout.widths.side}px">
  <div class={["left", { isClosed: !isShown("left") }]}>
    <LeftDock />{#if !screen.isPhone}<ColumnEdge column="left" />{/if}
  </div>
  <main inert={panelLayout.hasArtefact && panelLayout.widths.coversChat}>
    {#if isBlocked}
      <TopBar title="Not connected" hasBack={false} />
      <EmptyMain><NotConnected status={helper.status} /></EmptyMain>
    {:else}
      {@render children()}
    {/if}
  </main>
  {#if !screen.isPhone && panelLayout.isLoaded}
    {#if isShown("bottom")}<div class="bottom"><Dock side="bottom" /></div>{/if}
    {#if panelLayout.hasArtefact}
      <div class={["artefact", { coversChat: panelLayout.widths.coversChat }]}>
        <ArtefactColumn />{#if !panelLayout.widths.coversChat}<ColumnEdge column="artefact" />{/if}
      </div>
    {:else if isShown("right")}
      <div class="right">
        <Dock side="right" />{#if !screen.isNarrow}<ColumnEdge column="right" />{/if}
      </div>
    {/if}
  {/if}
</div>
<LiftedPanel />
<DeleteDialog />
<RenameDialog />
<Shortcuts />
<PassingMessage />

<style>
  .shell {
    height: 100dvh;
    display: grid;
    grid-template-columns: auto minmax(0, 1fr) auto;
    grid-template-rows: minmax(0, 1fr) auto auto;

    @media (width < 720px) {
      grid-template-columns: minmax(0, 1fr);
    }
  }

  .left,
  .right,
  .artefact {
    position: relative;
    grid-row: 1 / -1;
    min-height: 0;
    display: grid;
  }

  .left {
    grid-column: 1;
  }

  .artefact {
    grid-column: 3;
    width: var(--side-width);

    &.coversChat {
      z-index: 4;
      grid-column: 2;
    }
  }

  .bottom {
    grid-row: 2;
  }

  .right {
    grid-column: 3;

    @media (width < 1100px) {
      grid-column: 2;
      grid-row: 3;
    }
  }

  main,
  .bottom {
    grid-column: 2;
    min-width: 0;
  }

  main {
    grid-row: 1;
    min-height: 0;
    container-type: inline-size;
    display: flex;
    flex-direction: column;
  }

  @media (width >= 720px) {
    .left.isClosed {
      display: none;
    }
  }

  @media (width < 720px) {
    main {
      grid-column: 1;
      grid-row: 1 / -1;
    }

    .shell:not(.isListOnPhone) .left,
    .isListOnPhone main {
      display: none;
    }
  }
</style>
