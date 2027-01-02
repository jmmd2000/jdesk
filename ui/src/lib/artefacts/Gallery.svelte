<script lang="ts">
  import { tick } from "svelte";
  import { afterNavigate, goto } from "$app/navigation";
  import { resolve } from "$app/paths";
  import { page } from "$app/state";
  import { showUnseen } from "$lib/chats/approvals";
  import { chatTitle } from "$lib/chats/labels";
  import { formatWhen } from "$lib/chats/times";
  import { clock } from "$lib/clock.svelte";
  import Button from "$lib/components/Button.svelte";
  import Icon from "$lib/components/Icon.svelte";
  import Notice from "$lib/components/Notice.svelte";
  import { helper } from "$lib/helper.svelte";
  import EmptyMain from "$lib/shell/EmptyMain.svelte";
  import TopBar from "$lib/shell/TopBar.svelte";
  import { galleryAddress } from "./artefactAddress";
  import ArtefactLink from "./ArtefactLink.svelte";
  import { artefactMotion } from "./artefactMotion.svelte";
  import ArtefactPane from "./ArtefactPane.svelte";
  import ArtefactThumb from "./ArtefactThumb.svelte";
  import { kindNames, newestVersion } from "./display";
  import { forgetGalleryPlace, groupByProject, keepGalleryPlace, keptGalleryPlace } from "./gallery";

  /** The artefacts of every chat, by project. */
  const status = $derived(helper.rows.galleryStatus);
  const groups = $derived(status === "ready" ? groupByProject(helper.rows.listArtefacts(), helper.rows.listChats(), helper.rows.listProjects()) : []);

  const openedID = $derived(page.url.searchParams.get("artefact"));
  const items = $derived(groups.flatMap(group => group.items));
  const opened = $derived(items.find(({ artefact }) => artefact.row.id === openedID)?.artefact);
  let scroller = $state<HTMLDivElement>();
  let viewer = $state<HTMLDivElement>();
  let returnTo = $state<App.PageState["galleryReturn"]>();

  $effect(() => helper.openGallery());

  $effect(() => {
    if (openedID) returnTo ??= page.state.galleryReturn ?? keptGalleryPlace(openedID) ?? { id: openedID, scroll: 0 };
  });

  afterNavigate(({ to }) => {
    if (to?.url.searchParams.has("artefact") === false) restoreTile();
  });

  function restoreTile(): void {
    if (!returnTo || !scroller) return;
    const { id, scroll } = returnTo;
    const tile = scroller.querySelector<HTMLElement>(`[data-gallery-tile="${CSS.escape(id)}"]`);
    if (tile) {
      scroller.scrollTop = scroll;
      tile.focus({ preventScroll: true });
    }
    returnTo = undefined;
    forgetGalleryPlace();
  }

  $effect(() => {
    if (openedID && viewer) {
      void tick().then(() => viewer?.querySelector<HTMLElement>('button[aria-label="Close"]')?.focus());
    }
  });

  function openTile(event: MouseEvent, id: string): void {
    if (event.button !== 0 || event.ctrlKey || event.metaKey || event.shiftKey || event.altKey) return;
    event.preventDefault();
    const galleryReturn = { id, scroll: scroller?.scrollTop ?? 0 };
    keepGalleryPlace(id, galleryReturn);
    // eslint-disable-next-line svelte/no-navigation-without-resolve -- galleryAddress resolves it
    void goto(galleryAddress(id), { keepFocus: true, noScroll: true, state: { galleryReturn } });
  }

  function close(): void {
    if (page.state.galleryReturn) history.back();
    else void goto(resolve("/artefacts"), { replaceState: true, keepFocus: true, noScroll: true });
  }

  function handleKey(event: KeyboardEvent): void {
    if (!openedID || event.defaultPrevented || event.ctrlKey || event.metaKey || event.altKey) return;
    if (event.target instanceof Element && event.target.closest("dialog[open], [role=menu], input, textarea, [contenteditable=true]")) return;
    if (event.key === "Escape") {
      event.preventDefault();
      close();
      return;
    }
    if (event.key !== "ArrowLeft" && event.key !== "ArrowRight") return;
    const index = items.findIndex(({ artefact }) => artefact.row.id === openedID);
    if (index < 0) return;
    const next = items[index + (event.key === "ArrowLeft" ? -1 : 1)];
    if (!next) return;
    event.preventDefault();
    keepGalleryPlace(next.artefact.row.id, returnTo);
    // eslint-disable-next-line svelte/no-navigation-without-resolve -- galleryAddress resolves it
    void goto(galleryAddress(next.artefact.row.id), { replaceState: true, noScroll: true, state: page.state });
  }
</script>

<svelte:window onkeydown={handleKey} />
<TopBar title="Artefacts" />
<div class="workspace">
  <div class="listing" inert={openedID !== null}>
    <EmptyMain bind:scroller>
      {#if status === "failed"}
        <div class="board">
          <Notice title="The artefacts didn't load">
            {#snippet footer()}<Button onclick={() => helper.openGallery()}>Retry</Button>{/snippet}
          </Notice>
        </div>
      {:else if status === "ready"}
        <div class="board">
          {#each groups as group (group.key)}
            <section aria-label={group.name}>
              <h2>{group.name} <span class="count">{group.items.length}</span></h2>
              <ul>
                {#each group.items as { artefact, chat } (artefact.row.id)}
                  {@const version = newestVersion(artefact)}
                  <li>
                    <ArtefactLink
                      artefact={artefact.row}
                      href={galleryAddress(artefact.row.id)}
                      picture="gallery"
                      data-gallery-tile={artefact.row.id}
                      onclick={event => openTile(event, artefact.row.id)}
                    >
                      <span class="tile">
                        <span class="picture" style:view-transition-name={artefactMotion.pictureName(artefact.row.id, "gallery")}><ArtefactThumb artefact={artefact.row} {version} /></span>
                        <b title={showUnseen(artefact.row.path)}>{showUnseen(artefact.row.path)}</b>
                        <small>{kindNames[artefact.row.kind]} · Version {version.position} · {formatWhen(version.seen_at, clock.minute)}</small>
                        <small>{chatTitle(chat)}</small>
                      </span>
                    </ArtefactLink>
                  </li>
                {/each}
              </ul>
            </section>
          {:else}
            <p>No artefacts yet</p>
          {/each}
        </div>
      {/if}
    </EmptyMain>
  </div>
  {#if openedID}
    <div class="viewer" bind:this={viewer}>
      {#if opened}
        {#key openedID}<ArtefactPane artefact={opened} position={page.url.searchParams.get("version")} inGallery onclose={close} />{/key}
      {:else}
        <div class="viewerHead">
          <Button variant="quiet" isSquare aria-label="Close" onclick={close}><Icon name="close" /></Button>
        </div>
        {#if status === "ready"}<Notice title="Artefact not found" />{:else if status === "failed"}
          <Notice title="The artefacts didn't load">
            {#snippet footer()}<Button onclick={() => helper.openGallery()}>Retry</Button>{/snippet}
          </Notice>
        {/if}
      {/if}
    </div>
  {/if}
</div>

<style>
  .workspace,
  .listing,
  .viewer {
    position: relative;
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }

  .viewer {
    position: absolute;
    inset: 0;
    background: var(--background);
  }

  .viewerHead {
    display: flex;
    justify-content: flex-end;
    padding: 12px 16px;
  }

  .board {
    padding: 24px;
    /* The clouds show under the board and not behind its text. */
    background: var(--background);

    @media (width < 720px) {
      padding: 16px;
    }
  }

  section + section {
    margin-top: 28px;
  }

  h2 {
    height: 20px;
    margin-bottom: 10px;
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: calc(13px * var(--text-scale));
    font-weight: 600;

    @media (width < 720px) {
      font-size: calc(14px * var(--text-scale));
    }
  }

  .count {
    font-size: calc(12px * var(--text-scale));
    font-weight: 500;
    font-variant-numeric: tabular-nums;
    color: var(--text-tertiary);
  }

  ul {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(100%, 340px), 1fr));
    gap: 24px 16px;
  }

  li {
    min-width: 0;
  }

  .tile {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 2px;
  }

  .picture {
    aspect-ratio: 16 / 10;
    margin-bottom: 6px;
    display: grid;
  }

  .tile:hover .picture > :global(.thumb) {
    border-color: var(--text-tertiary);
  }

  b,
  small {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  b {
    font: 500 calc(12.5px * var(--text-scale))/1.5 var(--mono);
    letter-spacing: 0;
  }

  small {
    font-size: calc(12px * var(--text-scale));
    font-variant-numeric: tabular-nums;
    color: var(--text-tertiary);
  }

  p {
    color: var(--text-tertiary);
  }
</style>
