<script lang="ts">
  import { agentNames } from "$lib/chats/labels";
  import { waitingMessages } from "$lib/chats/queue";
  import Button from "$lib/components/Button.svelte";
  import Icon from "$lib/components/Icon.svelte";
  import { describeProblem } from "$lib/data/problems";
  import { helper } from "$lib/helper.svelte";
  import type { ChatRow } from "$lib/messages/rows";
  import Composer from "./Composer.svelte";
  import ModePicker from "./ModePicker.svelte";
  import Queue from "./Queue.svelte";

  /** The message box of a chat, with the messages that wait, the mode and the way to stop a turn. */
  let { chat }: { chat: ChatRow } = $props();

  let problem = $state<string | null>(null);

  const rows = $derived(helper.rows.chatRows(chat.id));
  const waiting = $derived(waitingMessages(chat, rows));
  const modes = $derived(rows.segments.at(-1)?.options?.modes ?? []);
  const isStopping = $derived(chat.state === "stopping");
  // Only the state when the chat opens matters.
  // svelte-ignore state_referenced_locally
  const hasFocus = helper.rows.openRequests(chat.id).length === 0;

  async function send(text: string): Promise<boolean> {
    await helper.actions.sendPrompt(chat.id, text);
    return true;
  }

  async function run(action: Promise<void>): Promise<void> {
    problem = null;
    try {
      await action;
    } catch (error) {
      problem = `${describeProblem(error)}.`;
    }
  }
</script>

<div class="composer">
  <div class="column">
    {#if waiting}
      <Queue {waiting} release={() => run(helper.actions.releaseQueue(chat.id))} remove={promptID => run(helper.actions.removePrompt(chat.id, promptID))} />
    {/if}
    <Composer draftKey={chat.id} placeholder="Message {chat.agent ? agentNames[chat.agent] : ''}" {hasFocus} {send} bind:problem>
      {#snippet pickers()}
        <ModePicker {modes} chosen={chat.mode} choose={mode => run(helper.actions.setMode(chat.id, mode))} />
      {/snippet}
      {#snippet actions()}
        {#if chat.state !== "idle"}
          <Button isSquare aria-label={isStopping ? "Stopping" : "Stop"} disabled={isStopping} onclick={() => run(helper.actions.cancelTurn(chat.id))}><Icon name="stop" /></Button>
        {/if}
      {/snippet}
    </Composer>
  </div>
</div>

<style>
  .composer {
    flex: none;
    padding: 12px 24px 20px;

    @media (width < 720px) {
      padding: 12px 16px 16px;
    }
  }

  .column {
    max-width: 800px;
  }
</style>
