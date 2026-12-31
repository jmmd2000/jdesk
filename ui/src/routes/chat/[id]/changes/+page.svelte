<script lang="ts">
  import { goto } from "$app/navigation";
  import { resolve } from "$app/paths";
  import { page } from "$app/state";
  import ChangesView from "$lib/changes/ChangesView.svelte";
  import { changesAddress } from "$lib/changes/chatAddresses";
  import { chatPlace, chatTitle } from "$lib/chats/labels";
  import Button from "$lib/components/Button.svelte";
  import { helper } from "$lib/helper.svelte";
  import ChatNotFound from "$lib/shell/ChatNotFound.svelte";
  import TopBar from "$lib/shell/TopBar.svelte";
  import { openChat } from "$lib/shell/openChat.svelte";

  const chat = $derived(openChat.row);

  /** On a phone a file fills the screen, so the way back leads to the list first. */
  function wayBack(chatID: string): { address: string; label: string } {
    if (page.url.searchParams.has("file")) return { address: changesAddress(chatID), label: "Files" };
    return { address: resolve("/chat/[id]", { id: chatID }), label: "Chat" };
  }
</script>

{#if chat}
  <TopBar title="Changes" place="{chatTitle(chat)} · {chatPlace(chat, helper.rows.findProject(chat.project_id))}" back={wayBack(chat.id)}>
    {#snippet controls()}<Button onclick={() => goto(resolve("/chat/[id]", { id: chat.id }))}>Back to chat</Button>{/snippet}
  </TopBar>
  {#key chat.id}<ChangesView {chat} />{/key}
{:else}
  <ChatNotFound />
{/if}
