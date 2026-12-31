<script lang="ts">
  import { showUnseen } from "$lib/chats/approvals";
  import type { ArtefactRow, ArtefactVersionRow } from "$lib/messages/rows";
  import ArtefactLink from "./ArtefactLink.svelte";
  import { artefactMotion } from "./artefactMotion.svelte";
  import ArtefactThumb from "./ArtefactThumb.svelte";
  import { kindNames, pickVersion } from "./display";
  import { openArtefact } from "./openArtefact.svelte";

  /** An artefact in the thread, at the version its turn left. */
  let { artefact, version }: { artefact: ArtefactRow; version: ArtefactVersionRow } = $props();

  const name = $derived(showUnseen(artefact.path));
  const open = $derived(openArtefact.artefact);
  const isOpen = $derived(open?.row.id === artefact.id && pickVersion(open, openArtefact.position).id === version.id);
</script>

<ArtefactLink {artefact} position={version.position} picture={version.id} isCurrent={isOpen}>
  <span class={["card", { isOpen }]}>
    <span class="picture" style:view-transition-name={artefactMotion.pictureName(artefact.id, version.id)}><ArtefactThumb {artefact} {version} /></span>
    <span class="words">
      <b title={name}>{name}</b>
      <small>{kindNames[artefact.kind]} · Version {version.position}</small>
    </span>
    <span class="open">Open</span>
  </span>
</ArtefactLink>

<style>
  .card {
    padding: 12px 16px 12px 12px;
    border: 1px solid var(--border);
    border-radius: var(--radius-large);
    background: var(--background-subtle);
    display: flex;
    align-items: center;
    gap: 16px;
    transition: border-color 120ms var(--ease);

    &:hover,
    &.isOpen {
      border-color: var(--text-tertiary);
    }
  }

  .picture {
    flex: none;
    width: 112px;
    height: 72px;
    display: grid;

    @container (width < 460px) {
      width: 72px;
      height: 54px;
    }
  }

  .words {
    min-width: 0;
    display: grid;
  }

  b,
  small {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  b {
    font-size: calc(15px * var(--text-scale));
    font-weight: 600;
  }

  small {
    font-size: calc(13px * var(--text-scale));
    color: var(--text-tertiary);
  }

  .open {
    flex: none;
    margin-left: auto;
    font-size: calc(13px * var(--text-scale));
    font-weight: 500;
    color: var(--text-secondary);

    @container (width < 460px) {
      display: none;
    }
  }
</style>
