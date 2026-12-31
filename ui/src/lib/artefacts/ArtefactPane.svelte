<script lang="ts">
  import { goto } from "$app/navigation";
  import { page } from "$app/state";
  import { showUnseen } from "$lib/chats/approvals";
  import { formatSize } from "$lib/chats/attachments";
  import { formatWhen } from "$lib/chats/times";
  import { clock } from "$lib/clock.svelte";
  import Button from "$lib/components/Button.svelte";
  import Icon from "$lib/components/Icon.svelte";
  import { contentAddress } from "$lib/data/content";
  import type { Artefact } from "$lib/data/rowStore";
  import { screen } from "$lib/screen.svelte";
  import ArtefactLink from "./ArtefactLink.svelte";
  import { artefactMotion } from "./artefactMotion.svelte";
  import PageBar from "./PageBar.svelte";
  import PageFrame from "./PageFrame.svelte";
  import TextArtefact from "./TextArtefact.svelte";
  import VersionPicker from "./VersionPicker.svelte";
  import { chooseDisplay, newestVersion, pickVersion } from "./display";

  /** One artefact at one version. `position` is as in the page's address. */
  let { artefact, position }: { artefact: Artefact; position: string | null } = $props();

  const row = $derived(artefact.row);
  const name = $derived(showUnseen(row.path));
  const version = $derived(pickVersion(artefact, position));
  const newest = $derived(newestVersion(artefact));
  const display = $derived(chooseDisplay(row.kind, version.size));
</script>

<article aria-label={name}>
  <!-- On a phone the top bar has the name and the way back. -->
  {#if !screen.isPhone}
    <header>
      <b title={name}>{name}</b>
      <!-- eslint-disable-next-line svelte/no-navigation-without-resolve -- it is this page's own address -->
      <Button variant="quiet" isSquare isSmall aria-label="Close" onclick={() => goto(page.url.pathname, { keepFocus: true, noScroll: true })}><Icon name="close" /></Button>
    </header>
  {/if}
  {#if version.id !== newest.id}
    <div class="older" role="status">
      <i></i>Older version: {version.position} of {newest.position}, {formatWhen(version.seen_at, clock.minute)}
      <span><ArtefactLink artefact={row} replacesState>Show newest</ArtefactLink></span>
    </div>
  {/if}
  {#if display === "page"}<PageBar artefact={row} {version} />{/if}
  <div class={["sheet", display]} style:view-transition-name={artefactMotion.transitionName(row.id)}>
    {#key `${version.content_hash} ${row.scripts_allowed}`}
      {#if display === "page"}
        <PageFrame artefact={row} {version} />
      {:else if display === "markdown" || display === "text"}
        <TextArtefact hash={version.content_hash} isMarkdown={display === "markdown"} />
      {:else if display === "image"}
        <img src={contentAddress(version.content_hash)} alt={name} />
      {:else if display === "empty"}
        <p>Empty file</p>
      {:else}
        <p>
          <Icon name="file" />{formatSize(version.size)}
          <!-- eslint-disable-next-line svelte/no-navigation-without-resolve -- the helper serves the file, not the app -->
          <a href={contentAddress(version.content_hash)} download={row.path.split("/").at(-1)}>Download</a>
        </p>
      {/if}
    {/key}
  </div>
  {#if artefact.versions.length > 1}<VersionPicker {artefact} shown={version} />{/if}
</article>

<style>
  article {
    flex: 1;
    min-width: 0;
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  header {
    flex: none;
    height: 32px;
    /* The sheet is close under the name. */
    margin-bottom: -8px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }

  b {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font: 600 12.5px var(--mono);
    letter-spacing: 0;
  }

  .older {
    flex: none;
    min-height: 32px;
    padding: 4px 10px;
    border: 1px solid var(--border);
    border-radius: var(--radius-medium);
    background: var(--background);
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 12.5px;

    & i {
      flex: none;
      width: 6px;
      height: 6px;
      border-radius: 50%;
      background: var(--warning);
    }

    & span {
      flex: none;
      margin-left: auto;
      font-weight: 500;
      text-decoration: underline;
      text-underline-offset: 2px;
    }

    @media (width < 720px) {
      min-height: 44px;
      font-size: 13.5px;

      & span {
        padding: 10px 0;
      }
    }
  }

  .sheet {
    flex: 0 1 auto;
    min-height: 0;
    padding: 24px 28px;
    border: 1px solid var(--border);
    border-radius: var(--radius-large);
    background: var(--background);
    box-shadow: var(--shadow-small);
    overflow: hidden auto;

    &.page {
      flex: 1;
      padding: 0;
      overflow: hidden;
    }

    &.image {
      padding: 0;
    }

    &.text {
      padding: 14px 16px;
    }

    @media (width < 720px) {
      padding: 16px;
    }
  }

  img {
    display: block;
    max-width: 100%;
    margin: 0 auto;
  }

  p {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 13px;
    color: var(--text-secondary);
  }

  a {
    margin-left: auto;
    font-weight: 500;
    color: var(--text);
    text-underline-offset: 2px;
  }
</style>
