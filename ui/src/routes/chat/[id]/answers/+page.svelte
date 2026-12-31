<script lang="ts">
  import { goto } from "$app/navigation";
  import { resolve } from "$app/paths";
  import { chatPlace, chatTitle } from "$lib/chats/labels";
  import Button from "$lib/components/Button.svelte";
  import { helper } from "$lib/helper.svelte";
  import ChatNotFound from "$lib/shell/ChatNotFound.svelte";
  import TopBar from "$lib/shell/TopBar.svelte";
  import { openChat } from "$lib/shell/openChat.svelte";
  import AnswersView from "$lib/subagents/AnswersView.svelte";

  const chat = $derived(openChat.row);
</script>

{#if chat}
  {@const address = resolve("/chat/[id]", { id: chat.id })}
  <TopBar title="Answers" place="{chatTitle(chat)} · {chatPlace(chat, helper.rows.findProject(chat.project_id))}" back={{ address, label: "Chat" }}>
    {#snippet controls()}<Button onclick={() => goto(resolve("/chat/[id]", { id: chat.id }))}>Back to chat</Button>{/snippet}
  </TopBar>
  <AnswersView {chat} />
{:else}
  <ChatNotFound />
{/if}
