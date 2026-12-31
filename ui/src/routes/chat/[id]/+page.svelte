<script lang="ts">
  import { page } from "$app/state";
  import ArtefactScreen from "$lib/artefacts/ArtefactScreen.svelte";
  import { openArtefact } from "$lib/artefacts/openArtefact.svelte";
  import ChatView from "$lib/chat/ChatView.svelte";
  import { chatPlace, chatTitle } from "$lib/chats/labels";
  import { helper } from "$lib/helper.svelte";
  import { screen } from "$lib/screen.svelte";
  import ChatNotFound from "$lib/shell/ChatNotFound.svelte";
  import TopBar from "$lib/shell/TopBar.svelte";
  import { openChat } from "$lib/shell/openChat.svelte";

  const chat = $derived(openChat.row);

  $effect(() => {
    if (chat) helper.openArtefacts(chat.id);
  });
</script>

{#if chat && screen.isPhone && openArtefact.isWanted}
  <ArtefactScreen {chat} />
{:else if chat}
  <TopBar title={chatTitle(chat)} place={chatPlace(chat, helper.rows.findProject(chat.project_id))} />
  {#key chat.id}<ChatView {chat} wantedCallID={page.url.searchParams.get("call")} />{/key}
{:else}
  <ChatNotFound />
{/if}
