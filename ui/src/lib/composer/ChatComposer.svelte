<script lang="ts">
  import { onDestroy } from "svelte";
  import { agentNames } from "$lib/chats/labels";
  import { lastMessage } from "$lib/chats/lastMessage";
  import { modeOptions } from "$lib/chats/modes";
  import { withSession, type PickedModel } from "$lib/chats/models";
  import { isOpenElsewhere, waitingMessages } from "$lib/chats/queue";
  import { findRunningTurn } from "$lib/chats/turns";
  import { describeProblem, hasCode } from "$lib/data/problems";
  import { helper } from "$lib/helper.svelte";
  import { Handover } from "$lib/handover/handover.svelte";
  import HandoverCard from "$lib/handover/HandoverCard.svelte";
  import type { ChatRow } from "$lib/messages/rows";
  import { agentList } from "./agentList.svelte";
  import { ChatSender } from "./chatSender.svelte";
  import Composer from "./Composer.svelte";
  import { draftFor } from "./drafts.svelte";
  import ModelPicker from "./ModelPicker.svelte";
  import OptionPicker from "./OptionPicker.svelte";
  import Queue from "./Queue.svelte";
  import SendObstacles from "./SendObstacles.svelte";

  /** The message box of a chat, with the messages that wait, the pickers and the way to stop a turn. */
  let { chat }: { chat: ChatRow } = $props();

  let problem = $state<string | null>(null);
  let composer = $state<Composer>();
  // A message box belongs to one chat for as long as it exists.
  // svelte-ignore state_referenced_locally
  const handover = new Handover(chat.id);
  // svelte-ignore state_referenced_locally
  const sender = new ChatSender(() => chat, draftFor(chat.id));

  const rows = $derived(helper.rows.chatRows(chat.id));
  const waiting = $derived(waitingMessages(chat, rows));
  let hasQueueRoom = $state(false);

  $effect(() => {
    if (chat.state === "idle") hasQueueRoom = false;
    else if (waiting) hasQueueRoom = true;
  });

  const isHeldElsewhere = $derived(isOpenElsewhere(chat));
  const session = $derived(rows.segments.at(-1));
  const agents = $derived(chat.agent ? withSession(agentList.agents, chat.agent, session?.options) : agentList.agents);
  /** Until its session is open, an agent offers what it did in its last one. */
  const options = $derived(agents.find(choice => choice.agent === chat.agent)?.options);
  const isStopping = $derived(chat.state === "stopping");
  const runningTurnID = $derived(findRunningTurn(rows)?.id ?? null);
  /** A turn runs and its row is not in yet, so it can't be named. */
  const isTurnUnknown = $derived(runningTurnID === null && chat.turn_started_at !== null);
  // Only the state when the chat opens matters.
  // svelte-ignore state_referenced_locally
  const hasFocus = helper.rows.openRequests(chat.id).length === 0;

  $effect(() => {
    if (helper.agentsVersion > 0) void loadAgents();
  });

  onDestroy(() => sender.trust.request?.answer(false));

  async function loadAgents(): Promise<void> {
    problem = (await agentList.load()) ?? problem;
  }

  function pickModel({ agent, model }: PickedModel): void {
    problem = null;
    handover.close();
    if (agent !== chat.agent) {
      if (chat.state === "idle") void handover.open({ agent, model });
      else problem = "A turn is still running. Hand over when it ends.";
      return;
    }
    if (model !== null) void run(helper.actions.setOption(chat.id, "model", model));
  }

  /** Sends what the other program held up: the messages that wait, or the one in the box. */
  async function resend(): Promise<void> {
    if (isHeldElsewhere) await run(release());
    else await composer?.submit();
  }

  async function release(): Promise<void> {
    await sender.startTurn(() => helper.actions.releaseQueue(chat.id));
  }

  async function run(action: Promise<void>): Promise<void> {
    problem = null;
    try {
      await action;
    } catch (error) {
      // The notice says it already.
      if (!hasCode(error, "open_elsewhere")) problem = `${describeProblem(error)}.`;
    }
  }
</script>

<div class="composer">
  <div class="column">
    <SendObstacles {chat} {sender} isQueueHeld={isHeldElsewhere} bind:problem {resend} />
    <HandoverCard {handover} {agents} />
    {#if waiting || hasQueueRoom}
      <div class:hasQueueRoom>
        {#if waiting}<Queue {waiting} agent={chat.agent} release={() => run(release())} remove={promptID => run(helper.actions.removePrompt(chat.id, promptID))} />{/if}
      </div>
    {/if}
    <Composer
      draftKey={chat.id}
      placeholder="Message {chat.agent ? agentNames[chat.agent] : ''}"
      commands={session?.commands ?? []}
      agent={chat.agent}
      folder={chat.folder}
      {hasFocus}
      lastMessage={lastMessage(chat, rows)}
      showSending
      send={(message, isOtherWay, promptID) => sender.send(message, isOtherWay, promptID)}
      ontyping={() => sender.startAhead()}
      stop={chat.state === "idle" ? null : { isStopping, isDisabled: isStopping || isTurnUnknown, run: () => void run(helper.actions.cancelTurn(chat.id, runningTurnID)) }}
      bind:problem
      bind:this={composer}
    >
      {#snippet pickers()}
        {#if chat.agent}<ModelPicker {agents} chosen={{ agent: chat.agent, model: chat.model }} hasStarted choose={pickModel} />{/if}
        <OptionPicker label="Effort" options={options?.efforts ?? []} chosen={chat.effort} suffix="effort" choose={effort => run(helper.actions.setOption(chat.id, "effort", effort))} />
        <OptionPicker label="Mode" options={chat.agent ? modeOptions(chat.agent, options?.modes ?? []) : []} chosen={chat.mode} choose={mode => run(helper.actions.setOption(chat.id, "mode", mode))} />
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

  .hasQueueRoom {
    --waiting-height: min(calc(30dvh - 8px), 70px);

    height: calc(var(--waiting-height) + 8px);

    @media (width < 720px) {
      --waiting-height: min(calc(30dvh - 8px), 94px);
    }
  }

  .column {
    max-width: var(--chat-width);
    margin: 0 auto;
  }
</style>
