<script lang="ts">
  import { resolve } from "$app/paths";
  import { showUnseen } from "$lib/chats/approvals";
  import { chatTitle } from "$lib/chats/labels";
  import Button from "$lib/components/Button.svelte";
  import Notice from "$lib/components/Notice.svelte";
  import { helper } from "$lib/helper.svelte";
  import type { ChatRow } from "$lib/messages/rows";
  import TopBar from "$lib/shell/TopBar.svelte";
  import ArtefactPane from "./ArtefactPane.svelte";
  import { openArtefact } from "./openArtefact.svelte";

  /** An open artefact on a phone, in place of its chat. */
  let { chat }: { chat: ChatRow } = $props();

  const artefact = $derived(openArtefact.artefact);
  const status = $derived(helper.rows.findPartStatus("artefacts", chat.id));
</script>

<TopBar title={artefact ? showUnseen(artefact.row.path) : "Artefact"} place={chatTitle(chat)} back={{ address: resolve("/chat/[id]", { id: chat.id }), label: "Chat" }} />
<div>
  {#if artefact}
    {#key artefact.row.id}<ArtefactPane {artefact} position={openArtefact.position} />{/key}
  {:else if status === "failed"}
    <Notice title="The artefact didn't load">
      {#snippet footer()}<Button onclick={() => helper.openArtefacts(chat.id)}>Retry</Button>{/snippet}
    </Notice>
  {:else if status === "ready"}
    <Notice title="Artefact not found" />
  {/if}
</div>

<style>
  div {
    flex: 1;
    min-height: 0;
    padding: 12px 16px 16px;
    display: flex;
    flex-direction: column;
  }
</style>
