<script lang="ts">
  import { goto } from "$app/navigation";
  import { resolve } from "$app/paths";
  import { laneWork } from "$lib/chats/lanes";
  import Button from "$lib/components/Button.svelte";
  import { helper } from "$lib/helper.svelte";
  import type { ChildChat } from "$lib/messages/rows";
  import LaneBody from "./LaneBody.svelte";

  /** What a child chat wrote and did, and the way to the whole chat. It is loaded when it is drawn. */
  let { chat }: { chat: ChildChat } = $props();

  const history = $derived(helper.rows.findHistory(chat.id));
  const rows = $derived(helper.rows.chatRows(chat.id));
  const isOwn = (row: { subagent_id: string | null }) => row.subagent_id === null;

  $effect(() => helper.openChat(chat.id));
</script>

{#if history?.status === "ready"}
  <LaneBody work={laneWork(rows.messages.filter(isOwn), rows.toolCalls.filter(isOwn), chat.child.status !== "running")} />
{:else if history?.status === "failed"}
  <p>The chat didn't load</p>
{/if}
<footer>
  {#if history?.status === "failed"}<Button onclick={() => helper.openChat(chat.id)}>Retry</Button>{/if}
  <Button onclick={() => goto(resolve("/chat/[id]", { id: chat.id }))}>Open chat</Button>
</footer>

<style>
  p {
    margin-top: 10px;
    font-size: calc(13px * var(--text-scale));
    color: var(--text-secondary);
  }

  footer {
    margin-top: 12px;
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }
</style>
