<script lang="ts">
  import { agentNames } from "$lib/chats/labels";
  import { modelName, withSession, type PickedModel } from "$lib/chats/models";
  import { waitingMessages } from "$lib/chats/queue";
  import Button from "$lib/components/Button.svelte";
  import Icon from "$lib/components/Icon.svelte";
  import Notice from "$lib/components/Notice.svelte";
  import { describeProblem } from "$lib/data/problems";
  import { helper } from "$lib/helper.svelte";
  import type { Agent, ChatRow } from "$lib/messages/rows";
  import { FolderTrust } from "$lib/trust/folderTrust.svelte";
  import TrustQuestion from "$lib/trust/TrustQuestion.svelte";
  import { agentList } from "./agentList.svelte";
  import Composer from "./Composer.svelte";
  import ModelPicker from "./ModelPicker.svelte";
  import OptionPicker from "./OptionPicker.svelte";
  import Queue from "./Queue.svelte";

  /** The message box of a chat, with the messages that wait, the pickers and the way to stop a turn. */
  let { chat }: { chat: ChatRow } = $props();

  const trust = new FolderTrust();
  let problem = $state<string | null>(null);
  /** A model of another agent that was picked. */
  let handover = $state.raw<{ agent: Agent; model: string | null } | null>(null);

  const rows = $derived(helper.rows.chatRows(chat.id));
  const waiting = $derived(waitingMessages(chat, rows));
  const session = $derived(rows.segments.at(-1));
  const options = $derived(session?.options);
  const agents = $derived(chat.agent ? withSession(agentList.agents, chat.agent, options) : agentList.agents);
  const isStopping = $derived(chat.state === "stopping");
  // Only the state when the chat opens matters.
  // svelte-ignore state_referenced_locally
  const hasFocus = helper.rows.openRequests(chat.id).length === 0;

  $effect(() => {
    if (helper.status === "ready") void loadAgents();
  });

  async function loadAgents(): Promise<void> {
    problem = (await agentList.load()) ?? problem;
  }

  function pickModel({ agent, model }: PickedModel): void {
    handover = agent === chat.agent ? null : { agent, model };
    if (handover || model === null) return;
    void run(helper.actions.setOption(chat.id, "model", model));
  }

  /** Sending can wake a sleeping chat, and its folder is checked again at each start. */
  async function startTurn(action: () => Promise<void>): Promise<boolean> {
    const { folder, agent } = chat;
    if (agent === null) {
      await action();
      return true;
    }
    const isDone = await trust.run(folder, agent, async () => {
      await action();
      return true;
    });
    return isDone !== null;
  }

  async function release(): Promise<void> {
    await startTurn(() => helper.actions.releaseQueue(chat.id));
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
    <TrustQuestion {trust} />
    {#if handover && chat.agent}
      <div class="handover">
        <Notice title="Handover to {agentNames[handover.agent]}">
          {modelName(agents, handover)} runs in {agentNames[handover.agent]}, so the chat would continue there. For now it stays in {agentNames[chat.agent]}.
          {#snippet footer()}<Button onclick={() => (handover = null)}>Close</Button>{/snippet}
        </Notice>
      </div>
    {/if}
    {#if waiting}
      <Queue {waiting} release={() => run(release())} remove={promptID => run(helper.actions.removePrompt(chat.id, promptID))} />
    {/if}
    <Composer
      draftKey={chat.id}
      placeholder="Message {chat.agent ? agentNames[chat.agent] : ''}"
      commands={session?.commands ?? []}
      folder={chat.folder}
      {hasFocus}
      send={message => startTurn(() => helper.actions.sendPrompt(chat.id, message))}
      bind:problem
    >
      {#snippet pickers()}
        {#if chat.agent}<ModelPicker {agents} chosen={{ agent: chat.agent, model: chat.model }} hasStarted choose={pickModel} />{/if}
        <OptionPicker label="Effort" options={options?.efforts ?? []} chosen={chat.effort} suffix="effort" choose={effort => run(helper.actions.setOption(chat.id, "effort", effort))} />
        <OptionPicker label="Mode" options={options?.modes ?? []} chosen={chat.mode} choose={mode => run(helper.actions.setOption(chat.id, "mode", mode))} />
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

  .handover {
    margin-bottom: 8px;
  }
</style>
