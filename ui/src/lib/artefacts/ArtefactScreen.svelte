<script lang="ts">
  import { showUnseen } from "$lib/chats/approvals";
  import { pageTitle, waitingChats } from "$lib/chats/waiting";
  import { helper } from "$lib/helper.svelte";
  import ConnectionBanner from "$lib/shell/ConnectionBanner.svelte";
  import ArtefactColumn from "./ArtefactColumn.svelte";
  import { openArtefact } from "./openArtefact.svelte";

  /** An open artefact on a phone, in place of its chat. */
  const artefact = $derived(openArtefact.artefact);
  const title = $derived(artefact ? showUnseen(artefact.row.path) : "Artefact");
</script>

<svelte:head><title>{pageTitle(title, waitingChats(helper.rows.listChats()).length)}</title></svelte:head>
<ConnectionBanner />
<ArtefactColumn />
