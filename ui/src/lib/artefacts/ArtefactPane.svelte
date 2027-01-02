<script lang="ts">
  import { goto } from "$app/navigation";
  import { resolve } from "$app/paths";
  import { page } from "$app/state";
  import { showUnseen } from "$lib/chats/approvals";
  import { formatSize } from "$lib/chats/attachments";
  import { formatWhen } from "$lib/chats/times";
  import { clock } from "$lib/clock.svelte";
  import Button from "$lib/components/Button.svelte";
  import Icon from "$lib/components/Icon.svelte";
  import type { MenuItem } from "$lib/components/Menu.svelte";
  import Picker from "$lib/components/Picker.svelte";
  import Segments from "$lib/components/Segments.svelte";
  import { contentAddress, readContentText } from "$lib/data/content";
  import { describeProblem } from "$lib/data/problems";
  import type { Artefact } from "$lib/data/rowStore";
  import { helper } from "$lib/helper.svelte";
  import type { ArtefactVersionRow } from "$lib/messages/rows";
  import { artefactAddress, galleryAddress } from "./artefactAddress";
  import ArtefactPage from "./ArtefactPage.svelte";
  import { artefactMotion } from "./artefactMotion.svelte";
  import { chooseDisplay, hasCode, newestVersion, pickVersion } from "./display";
  import { openArtefact } from "./openArtefact.svelte";
  import TextArtefact from "./TextArtefact.svelte";

  /** One artefact at one version. `position` is as in the page's address. */
  interface Props {
    artefact: Artefact;
    position: string | null;
    inGallery?: boolean;
    onclose?: () => void;
  }

  let { artefact, position, inGallery = false, onclose = () => void openArtefact.close() }: Props = $props();

  type View = "preview" | "code";
  const views: { value: View; name: string }[] = [
    { value: "preview", name: "Preview" },
    { value: "code", name: "Code" },
  ];
  let view = $state<View>("preview");
  let problem = $state<string | null>(null);

  const row = $derived(artefact.row);
  const name = $derived(showUnseen(row.path));
  const version = $derived(pickVersion(artefact, position));
  const newest = $derived(newestVersion(artefact));
  const canShowCode = $derived(hasCode(row.kind, version.size));
  const display = $derived(view === "code" && canShowCode ? "text" : chooseDisplay(row.kind, version.size));

  const versionItems: MenuItem[] = $derived(
    artefact.versions.toReversed().map(({ id, position: number, seen_at: seenAt }) => ({
      ...{ type: "choice", label: `Version ${number}`, note: formatWhen(seenAt, clock.minute), isChosen: id === version.id },
      choose: () => showVersion(number),
    }))
  );

  const menuItems: MenuItem[] = $derived([
    ...(row.kind === "html" ? pageItems(version) : []),
    ...(canShowCode ? [{ type: "action", label: "Copy code", isDisabled: false, run: () => void attempt(copyCode) } as const] : []),
  ]);

  function pageItems(shown: ArtefactVersionRow): MenuItem[] {
    return [
      { type: "switch", label: "Scripts", isOn: row.scripts_allowed, toggle: () => void attempt(() => helper.actions.setScripts(row.id, !row.scripts_allowed)) },
      { type: "action", label: "Open in tab", isDisabled: false, run: () => void attempt(() => openTab(shown)) },
    ];
  }

  /** The newest version has no number in the address, so the pane follows a newer one. */
  function showVersion(number: number): void {
    const picked = number === newest.position ? undefined : number;
    const address = inGallery ? galleryAddress(row.id, picked) : artefactAddress(row, picked);
    // eslint-disable-next-line svelte/no-navigation-without-resolve -- both address functions resolve the route
    void goto(address, { replaceState: true, keepFocus: true, noScroll: true, state: page.state });
  }

  async function attempt(action: () => Promise<void>): Promise<void> {
    problem = null;
    try {
      await action();
    } catch (error) {
      problem = `${describeProblem(error)}.`;
    }
  }

  async function openTab(shown: ArtefactVersionRow): Promise<void> {
    window.open(await helper.actions.openArtefact(row.id, shown.position), "_blank", "noopener,noreferrer");
  }

  async function copyCode(): Promise<void> {
    await navigator.clipboard.writeText(await readContentText(version.content_hash));
  }
</script>

<article aria-label={name} class:inGallery>
  <header>
    <b title={name}>{name}</b>
    {#if artefact.versions.length > 1}
      <span class="version"><Picker label="Version {version.position}" menuLabel="Versions" items={versionItems} size="medium">Version {version.position}</Picker></span>
    {/if}
    {#if canShowCode}<span class="views"><Segments label="View" options={views} value={view} onpick={picked => (view = picked)} /></span>{/if}
    {#if inGallery}<a class="openChat" href={resolve("/chat/[id]", { id: row.chat_id })}>Open chat</a>{/if}
    <span class="controls">
      {#if menuItems.length > 0}<Picker label="More" menuLabel="Artefact" items={menuItems} size="icon" isAtEnd><Icon name="more" /></Picker>{/if}
      <Button variant="quiet" isSquare aria-label="Close" onclick={onclose}><Icon name="close" /></Button>
    </span>
  </header>
  {#if problem}<p class="problem" role="alert">{problem}</p>{/if}
  <div class={["view", display]} style:view-transition-name={artefactMotion.openName(row.id)}>
    {#if display === "page"}
      <ArtefactPage artefact={row} {version} {inGallery} />
    {:else}
      {#key `${version.content_hash} ${display}`}
        {#if display === "markdown" || display === "text"}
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
    {/if}
  </div>
</article>

<style>
  article {
    flex: 1;
    min-width: 0;
    min-height: 0;
    border-left: 1px solid var(--border);
    background: var(--background);
    display: flex;
    flex-direction: column;

    @media (width < 720px) {
      border-left: 0;
    }
  }

  .inGallery {
    border-left: 0;

    @media (width < 720px) {
      & header {
        display: grid;
        grid-template-columns: auto minmax(0, 1fr) auto;
        grid-template-areas:
          "name name controls"
          "version chat views";
        gap: 4px 8px;
      }

      & b {
        grid-area: name;
      }

      & .version {
        grid-area: version;
      }

      & .openChat {
        grid-area: chat;
        justify-self: start;
        padding-inline: 0;
      }

      & .views {
        grid-area: views;
        margin: 0;
      }

      & .controls {
        grid-area: controls;
        justify-self: end;
      }
    }
  }

  .openChat {
    padding: 6px 8px;
    color: var(--text-secondary);
    font-size: calc(13px * var(--text-scale));
    text-decoration: none;
    white-space: nowrap;

    &:hover {
      color: var(--text);
      text-decoration: underline;
    }
  }

  /* As high as the top bar, so their lines meet. */
  header {
    flex: none;
    height: 52px;
    padding: 0 12px 0 16px;
    border-bottom: 1px solid var(--border);
    display: flex;
    align-items: center;
    gap: 8px;

    /* The name has a line of its own with the controls. */
    @media (width < 720px) {
      position: relative;
      height: auto;
      padding: 4px 8px 8px 16px;
      flex-wrap: wrap;
      gap: 0 8px;
    }
  }

  b {
    flex: 0 1 auto;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: calc(14px * var(--text-scale));
    font-weight: 600;

    @media (width < 720px) {
      flex: 1 1 calc(100% - 112px);
      font-size: calc(16px * var(--text-scale));
    }
  }

  .version,
  .views,
  .controls {
    flex: none;
    display: flex;
    align-items: center;
  }

  .version {
    @media (width < 720px) {
      order: 1;
      margin-left: -10px;
    }
  }

  .views {
    margin-left: auto;

    @media (width < 720px) {
      order: 2;
      margin-right: 8px;
    }
  }

  .controls {
    gap: 4px;

    header:not(:has(.views)) > & {
      margin-left: auto;
    }
  }

  .problem {
    flex: none;
    padding: 8px 16px;
    border-bottom: 1px solid var(--border);
  }

  .view {
    flex: 1;
    min-height: 0;
    overflow: hidden auto;

    &:not(.page, .image) {
      padding: 20px 16px;
    }

    /* A line of prose stays short enough to read in a wide pane. */
    &.markdown {
      padding-right: max(16px, 100% - 776px);
    }

    &.page {
      overflow: hidden;
      display: flex;
      flex-direction: column;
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
    font-size: calc(13px * var(--text-scale));
    color: var(--text-secondary);
  }

  a {
    margin-left: auto;
    font-weight: 500;
    color: var(--text);
    text-underline-offset: 2px;
  }
</style>
