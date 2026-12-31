<script lang="ts">
  import { waitingChats } from "$lib/chats/waiting";
  import { helper } from "$lib/helper.svelte";
  import RequestView from "$lib/requests/RequestView.svelte";
  import EmptyMain from "$lib/shell/EmptyMain.svelte";
  import TopBar from "$lib/shell/TopBar.svelte";
  import ChatTable from "./ChatTable.svelte";

  const chats = $derived(helper.rows.listChats());
  const waiting = $derived(waitingChats(chats));
  /** Each waiting chat with the oldest thing it asks. The next one shows once that is answered. */
  const asks = $derived(
    waiting.flatMap(chat => {
      const request = helper.rows.openRequests(chat.id)[0];
      return request ? [{ chat, request }] : [];
    })
  );
</script>

<TopBar title="Desk" />
<EmptyMain>
  <div class="board">
    {#if waiting.length > 0}
      <h2>Needs you <span>{waiting.length}</span></h2>
      <div class="asks">
        {#each asks as { chat, request } (request.row.id)}
          <RequestView {request} {chat} isOnDesk />
        {/each}
      </div>
    {/if}
    {#if chats.length > 0 || helper.rows.listUnopenedSessions().length > 0}
      <h2>Chats</h2>
      <ChatTable />
    {:else if helper.status === "ready"}
      <p>No chats yet</p>
    {/if}
  </div>
</EmptyMain>

<style>
  .board {
    padding: 24px;
    /* The clouds show under the board and not behind its text. */
    background: var(--background);

    @media (width < 720px) {
      padding: 16px;
    }
  }

  h2 {
    height: 20px;
    margin-bottom: 10px;
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: calc(13px * var(--text-scale));
    font-weight: 600;

    @media (width < 720px) {
      font-size: calc(14px * var(--text-scale));
    }
  }

  span {
    font-size: calc(12px * var(--text-scale));
    font-weight: 500;
    font-variant-numeric: tabular-nums;
    color: var(--text-tertiary);
  }

  .asks {
    margin-bottom: 28px;
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(100%, 320px), 1fr));
    gap: 12px;
  }

  p {
    color: var(--text-tertiary);
  }
</style>
