<script lang="ts">
  import Button from "$lib/components/Button.svelte";
  import { describeProblem } from "$lib/data/problems";
  import { helper } from "$lib/helper.svelte";
  import type { ArtefactRow, ArtefactVersionRow } from "$lib/messages/rows";
  import { panelDrag } from "$lib/shell/panelDrag.svelte";
  import { panelLayout } from "$lib/shell/panelLayout.svelte";

  /**
   * A page an agent made, in a frame. The page comes from the helper's second port and is never part of this one.
   * The address works once, so a change of version or of scripts needs a new frame.
   */
  let { artefact, version }: { artefact: ArtefactRow; version: ArtefactVersionRow } = $props();

  let address = $state<string | null>(null);
  let problem = $state<string | null>(null);

  async function load(): Promise<void> {
    problem = null;
    try {
      address = await helper.actions.openArtefact(artefact.id, version.position);
    } catch (error) {
      problem = `The artefact didn't load. ${describeProblem(error)}.`;
    }
  }

  void load();
</script>

{#if problem}
  <p role="alert">{problem} <Button onclick={() => void load()}>Retry</Button></p>
{:else if address}
  <!-- Never add allow-same-origin: the page could then read what the browser keeps for the helper's second port. -->
  <iframe
    title={artefact.path}
    sandbox={artefact.scripts_allowed ? "allow-scripts" : ""}
    referrerpolicy="no-referrer"
    src={address}
    class={{ isPassedOver: panelDrag.lifted || panelLayout.isResizing }}
  ></iframe>
{/if}

<style>
  iframe {
    width: 100%;
    height: 100%;
    border: 0;
    display: block;

    /* The frame would take the pointer from a panel or an edge that is dragged over it. */
    &.isPassedOver {
      pointer-events: none;
    }
  }

  p {
    padding: 16px;
    font-size: calc(13px * var(--text-scale));
    color: var(--text-secondary);
  }
</style>
