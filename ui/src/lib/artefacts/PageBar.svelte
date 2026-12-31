<script lang="ts">
  import Button from "$lib/components/Button.svelte";
  import { describeProblem } from "$lib/data/problems";
  import { helper } from "$lib/helper.svelte";
  import type { ArtefactRow, ArtefactVersionRow } from "$lib/messages/rows";

  /** Says whether a page can run scripts, and opens it in its own tab. */
  let { artefact, version }: { artefact: ArtefactRow; version: ArtefactVersionRow } = $props();

  let problem = $state<string | null>(null);

  async function attempt(action: () => Promise<void>): Promise<void> {
    problem = null;
    try {
      await action();
    } catch (error) {
      problem = describeProblem(error);
    }
  }

  async function openTab(): Promise<void> {
    window.open(await helper.actions.openArtefact(artefact.id, version.position), "_blank", "noopener,noreferrer");
  }
</script>

<div>
  <span class="scripts">
    {artefact.scripts_allowed ? "Scripts on" : "Scripts off"}
    <Button isSmall onclick={() => void attempt(() => helper.actions.setScripts(artefact.id, !artefact.scripts_allowed))}>
      {artefact.scripts_allowed ? "Turn off" : "Allow scripts"}
    </Button>
  </span>
  <span class="tab">
    <small>In its own tab it can still reach an outside address</small>
    <Button isSmall onclick={() => void attempt(openTab)}>Open in tab</Button>
  </span>
</div>
{#if problem}<p role="alert">{problem}</p>{/if}

<style>
  div {
    flex: none;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 8px 16px;
    font-size: 12px;
    color: var(--text-secondary);

    @media (width < 720px) {
      font-size: 13px;
    }
  }

  span {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .tab {
    flex: 1 1 auto;
    justify-content: flex-end;

    @media (width < 720px) {
      justify-content: space-between;
    }
  }

  small {
    font-size: inherit;
    color: var(--text-tertiary);
  }

  p {
    font-size: 12px;
    color: var(--text-secondary);
  }
</style>
