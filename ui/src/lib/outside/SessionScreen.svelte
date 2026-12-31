<script lang="ts">
  import { goto } from "$app/navigation";
  import { resolve } from "$app/paths";
  import TurnStatus from "$lib/chat/TurnStatus.svelte";
  import { chatPlace, chatTitle } from "$lib/chats/labels";
  import Button from "$lib/components/Button.svelte";
  import Notice from "$lib/components/Notice.svelte";
  import { helper } from "$lib/helper.svelte";
  import type { OutsideSessionRow } from "$lib/messages/rows";
  import EmptyMain from "$lib/shell/EmptyMain.svelte";
  import TopBar from "$lib/shell/TopBar.svelte";
  import TrustQuestion from "$lib/trust/TrustQuestion.svelte";
  import { SessionReader } from "./sessionReader.svelte";

  /** Opens a session from outside jdesk. Its chat takes this screen's place once it is read. */
  let { session }: { session: OutsideSessionRow } = $props();

  const reader = new SessionReader();
  let hasTried = false;

  $effect(() => {
    if (session.chat_id !== null) void showChat(session.chat_id);
    else if (helper.status === "ready" && !hasTried) void open();
  });

  // A question about the folder ends with the screen.
  $effect(() => () => reader.trust.request?.answer(false));

  async function open(): Promise<void> {
    hasTried = true;
    await reader.read(session);
  }

  async function showChat(chatID: string): Promise<void> {
    await goto(resolve("/chat/[id]", { id: chatID }), { replaceState: true });
  }
</script>

<TopBar title={chatTitle({ title: session.title, title_by_user: null })} place={chatPlace(session, helper.rows.findProject(session.project_id))} />
<EmptyMain>
  <div>
    {#if reader.trust.request}
      <TrustQuestion trust={reader.trust} />
    {:else if reader.isReading}
      <TurnStatus label="Reading the chat" />
    {:else if session.chat_id === null}
      <Notice title="The chat isn't open">
        {reader.problem}
        {#snippet footer()}<Button onclick={open}>Open</Button>{/snippet}
      </Notice>
    {/if}
  </div>
</EmptyMain>

<style>
  div {
    width: 100%;
    max-width: 688px;
    margin: auto;
    padding: 24px 24px 140px;

    @media (width < 720px) {
      padding: 16px 16px 140px;
    }
  }
</style>
