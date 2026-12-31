<script lang="ts">
  import { goto } from "$app/navigation";
  import { resolve } from "$app/paths";
  import { agentNames, chatPlace, chatTitle } from "$lib/chats/labels";
  import Button from "$lib/components/Button.svelte";
  import Notice from "$lib/components/Notice.svelte";
  import { helper } from "$lib/helper.svelte";
  import ChatLoading from "$lib/loading/ChatLoading.svelte";
  import { passRun } from "$lib/loading/loadingRun";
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
    passRun(session.id, chatID);
    await goto(resolve("/chat/[id]", { id: chatID }), { replaceState: true });
  }
</script>

<TopBar title={chatTitle({ title: session.title, title_by_user: null })} place={chatPlace(session, helper.rows.findProject(session.project_id))} />
{#if reader.isReading && !reader.trust.request}
  <div class="loading"><ChatLoading id={session.id} agent={session.agent} /></div>
  <!-- The chat's own message box comes in this place. -->
  <div class="box" aria-hidden="true"><p>Message {agentNames[session.agent]}</p></div>
{:else}
  <EmptyMain>
    <div class="content">
      {#if reader.trust.request}
        <TrustQuestion trust={reader.trust} />
      {:else if session.chat_id === null}
        <Notice title="The chat isn't open">
          {reader.problem}
          {#snippet footer()}<Button onclick={open}>Open</Button>{/snippet}
        </Notice>
      {/if}
    </div>
  </EmptyMain>
{/if}

<style>
  .loading {
    position: relative;
    flex: 1;
    min-height: 0;
  }

  .box {
    flex: none;
    padding: 12px 24px 20px;

    & > p {
      max-width: var(--chat-width);
      height: 94px;
      margin: 0 auto;
      padding: 12px 14px;
      border: 1px solid var(--border-strong);
      border-radius: var(--radius-large);
      color: var(--text-tertiary);
    }

    @media (width < 720px) {
      padding: 12px 16px 16px;
    }
  }

  .content {
    width: 100%;
    max-width: 688px;
    margin: auto;
    padding: 24px 24px 140px;

    @media (width < 720px) {
      padding: 16px 16px 140px;
    }
  }
</style>
