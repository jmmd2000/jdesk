<script lang="ts">
  import Button from "$lib/components/Button.svelte";
  import Icon from "$lib/components/Icon.svelte";
  import Notice from "$lib/components/Notice.svelte";
  import { helper } from "$lib/helper.svelte";
  import { openChat } from "$lib/shell/openChat.svelte";
  import ArtefactPane from "./ArtefactPane.svelte";
  import { openArtefact } from "./openArtefact.svelte";

  /** The artefact that the address names, or why it is not there. */
  const artefact = $derived(openArtefact.artefact);
  const chatID = $derived(openChat.row?.id);
  const status = $derived(chatID === undefined ? undefined : helper.rows.findPartStatus("artefacts", chatID));
</script>

{#if artefact}
  {#key artefact.row.id}<ArtefactPane {artefact} position={openArtefact.position} />{/key}
{:else}
  <section aria-label="Artefact">
    <header><Button variant="quiet" isSquare aria-label="Close" onclick={() => openArtefact.close()}><Icon name="close" /></Button></header>
    {#if chatID !== undefined && status === "failed"}
      <Notice title="The artefact didn't load">
        {#snippet footer()}<Button onclick={() => helper.openArtefacts(chatID)}>Retry</Button>{/snippet}
      </Notice>
    {:else if status === "ready"}
      <Notice title="Artefact not found" />
    {/if}
  </section>
{/if}

<style>
  section {
    flex: 1;
    min-width: 0;
    padding: 0 16px;
    border-left: 1px solid var(--border);
    background: var(--background);

    @media (width < 720px) {
      border-left: 0;
    }
  }

  header {
    height: 52px;
    margin-right: -4px;
    display: flex;
    align-items: center;
    justify-content: flex-end;
  }
</style>
