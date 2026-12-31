<script lang="ts">
  import { showUnseen } from "$lib/chats/approvals";
  import Icon from "$lib/components/Icon.svelte";
  import type { ArtefactRow, ArtefactVersionRow } from "$lib/messages/rows";
  import ArtefactLink from "./ArtefactLink.svelte";

  /** An artefact in the thread, at the version its turn left. */
  let { artefact, version }: { artefact: ArtefactRow; version: ArtefactVersionRow } = $props();
</script>

<ArtefactLink {artefact} position={version.position}>
  <span class="line">
    <Icon name="file" />
    <span class="name">{showUnseen(artefact.path)}</span>
    <span class="end">Version {version.position}</span>
  </span>
</ArtefactLink>

<style>
  .line {
    height: 34px;
    padding: 0 10px;
    border: 1px solid var(--border);
    border-radius: var(--radius-medium);
    display: flex;
    align-items: center;
    gap: 8px;
    transition: border-color 120ms var(--ease);

    & > :global(svg) {
      color: var(--text-tertiary);
    }

    &:hover {
      border-color: var(--border-strong);
    }

    @media (width < 720px) {
      height: 44px;
      padding: 0 12px;
    }
  }

  .name {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-family: var(--mono);
    font-size: 12.5px;
    letter-spacing: 0;

    @media (width < 720px) {
      font-size: 13.5px;
    }
  }

  .end {
    flex: none;
    margin-left: auto;
    font-size: 12px;
    color: var(--text-tertiary);

    @media (width < 720px) {
      font-size: 13px;
    }
  }
</style>
