<script lang="ts">
  import { goto } from "$app/navigation";
  import { resolve } from "$app/paths";
  import { page } from "$app/state";
  import ChatMenu from "$lib/archive/ChatMenu.svelte";
  import FilingProblem from "$lib/archive/FilingProblem.svelte";
  import ArtefactScreen from "$lib/artefacts/ArtefactScreen.svelte";
  import { openArtefact } from "$lib/artefacts/openArtefact.svelte";
  import ChatView from "$lib/chat/ChatView.svelte";
  import { chatPlace, chatTitle } from "$lib/chats/labels";
  import Button from "$lib/components/Button.svelte";
  import { helper } from "$lib/helper.svelte";
  import NewerCopy from "$lib/outside/NewerCopy.svelte";
  import SessionFollower from "$lib/outside/SessionFollower.svelte";
  import { screen } from "$lib/screen.svelte";
  import ChatNotFound from "$lib/shell/ChatNotFound.svelte";
  import { childModel } from "$lib/subagents/childModel";
  import TopBar from "$lib/shell/TopBar.svelte";
  import { openChat } from "$lib/shell/openChat.svelte";

  const chat = $derived(openChat.row);
  /** A child is not in the chat list, so its way back leads to the chat that started it. */
  const parentAddress = $derived(chat?.child ? resolve("/chat/[id]", { id: chat.child.parent_chat_id }) : null);

  /** The position is asked for with the message, because the message itself may not be loaded yet. */
  const wantedMessage = $derived.by(() => {
    const id = page.url.searchParams.get("message");
    const position = Number(page.url.searchParams.get("position"));
    return id !== null && Number.isInteger(position) ? { id, position } : null;
  });

  $effect(() => {
    if (chat) helper.openArtefacts(chat.id);
  });
</script>

{#if chat && screen.isPhone && openArtefact.isWanted}
  <ArtefactScreen />
{:else if chat}
  <TopBar
    title={chatTitle(chat)}
    place={[chat.child && childModel(chat), chatPlace(chat, helper.rows.findProject(chat.project_id))].filter(Boolean).join(" · ")}
    back={parentAddress ? { address: parentAddress, label: "Parent chat" } : undefined}
  >
    {#snippet controls()}
      <!-- eslint-disable-next-line svelte/no-navigation-without-resolve -- parentAddress is resolved -->
      {#if parentAddress}<Button onclick={() => goto(parentAddress)}>Parent chat</Button>{/if}
    {/snippet}
    {#snippet menu()}{#if !chat.child && helper.offers("archive")}<ChatMenu {chat} />{/if}{/snippet}
  </TopBar>
  <FilingProblem chatID={chat.id} />
  {#if chat.is_shared && chat.archived_at === null}
    <SessionFollower chatID={chat.id} />
    <NewerCopy {chat} />
  {/if}
  {#key chat.id}<ChatView {chat} wantedCallID={page.url.searchParams.get("call")} wantedSubagentID={page.url.searchParams.get("subagent")} {wantedMessage} />{/key}
{:else}
  <ChatNotFound />
{/if}
