<script lang="ts">
  import "@fontsource-variable/inter/wght.css";
  import "@fontsource-variable/inter/wght-italic.css";
  import "@fontsource-variable/geist-mono/wght.css";
  import "$lib/styles/tokens.css";
  import "$lib/styles/base.css";
  import { onMount } from "svelte";
  import { page } from "$app/state";
  import { helper } from "$lib/helper.svelte";
  import { waitingChats } from "$lib/chats/waiting";
  import { showAppBadge } from "$lib/shell/appBadge";
  import Dock from "$lib/shell/Dock.svelte";
  import { docks } from "$lib/shell/docks.svelte";
  import EmptyMain from "$lib/shell/EmptyMain.svelte";
  import LeftDock from "$lib/shell/LeftDock.svelte";
  import NotConnected from "$lib/shell/NotConnected.svelte";
  import TopBar from "$lib/shell/TopBar.svelte";

  let { children } = $props();

  const isOutdated = $derived(helper.status === "outdated");
  const isBlocked = $derived(isOutdated || (helper.status === "unreachable" && helper.rows.listChats().length === 0));
  /** A phone has room for the chat list or the main area, not both. */
  const isListOnPhone = $derived(page.route.id === "/" && !isBlocked);

  const waitingCount = $derived(waitingChats(helper.rows.listChats()).length);

  $effect(() => showAppBadge(waitingCount));

  onMount(() => {
    helper.start();
    return () => helper.stop();
  });
</script>

<div class={["shell", { isListOnPhone }]}>
  <div class={["left", { isClosed: !docks.left.isOpen }]}><LeftDock /></div>
  <main>
    {#if isBlocked}
      <TopBar title="Not connected" hasBack={false} />
      <EmptyMain><NotConnected {isOutdated} /></EmptyMain>
    {:else}
      {@render children()}
    {/if}
  </main>
  {#if docks.bottom.isOpen}<div class="bottom"><Dock side="bottom" /></div>{/if}
  {#if docks.right.isOpen}<div class="right"><Dock side="right" /></div>{/if}
</div>

<style>
  .shell {
    height: 100dvh;
    display: grid;
    grid-template-columns: auto minmax(0, 1fr) auto;
    grid-template-rows: minmax(0, 1fr) auto;

    @media (width < 720px) {
      grid-template-columns: minmax(0, 1fr);
    }
  }

  .left,
  .right {
    grid-row: 1 / -1;
    min-height: 0;
    display: grid;
  }

  .right {
    grid-column: 3;
  }

  main,
  .bottom {
    grid-column: 2;
    min-width: 0;
  }

  main {
    min-height: 0;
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
