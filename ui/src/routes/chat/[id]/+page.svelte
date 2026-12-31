<script lang="ts">
  import { page } from "$app/state";
  import ChatView from "$lib/chat/ChatView.svelte";
  import { chatPlace, chatTitle } from "$lib/chats/labels";
  import Notice from "$lib/components/Notice.svelte";
  import { helper } from "$lib/helper.svelte";
  import EmptyMain from "$lib/shell/EmptyMain.svelte";
  import TopBar from "$lib/shell/TopBar.svelte";

  const chat = $derived(helper.rows.findChat(page.params.id ?? ""));
</script>

{#if chat}
  <TopBar title={chatTitle(chat)} place={chatPlace(chat, helper.rows.findProject(chat.project_id))} />
  {#key chat.id}<ChatView {chat} />{/key}
{:else}
  <TopBar title="Chat" />
  <EmptyMain>
    {#if helper.status === "ready"}<div><Notice title="Chat not found" /></div>{/if}
  </EmptyMain>
{/if}

<style>
  div {
    width: 100%;
    max-width: 640px;
    margin: auto;
    padding: 0 24px 140px;
  }
</style>
