<script lang="ts">
  import { agentNames } from "$lib/chats/labels";
  import { lastMessage } from "$lib/chats/lastMessage";
  import { modeOptions } from "$lib/chats/modes";
  import { withSession, type PickedModel } from "$lib/chats/models";
  import { isOpenElsewhere, waitingMessages } from "$lib/chats/queue";
  import { findRunningTurn } from "$lib/chats/turns";
  import type { NewMessage } from "$lib/data/helperActions";
  import { describeProblem, hasCode } from "$lib/data/problems";
  import { helper } from "$lib/helper.svelte";
  import { Handover } from "$lib/handover/handover.svelte";
  import HandoverCard from "$lib/handover/HandoverCard.svelte";
  import type { ChatRow } from "$lib/messages/rows";
  import { whileWorking } from "$lib/preferences.svelte";
  import { chatCopies } from "$lib/outside/chatCopies.svelte";
  import OpenElsewhere from "$lib/outside/OpenElsewhere.svelte";
  import { FolderTrust } from "$lib/trust/folderTrust.svelte";
  import TrustQuestion from "$lib/trust/TrustQuestion.svelte";
  import { agentList } from "./agentList.svelte";
  import { AheadStart } from "./aheadStart";
  import Composer from "./Composer.svelte";
  import { draftFor } from "./drafts.svelte";
  import ModelPicker from "./ModelPicker.svelte";
  import OptionPicker from "./OptionPicker.svelte";
  import Queue from "./Queue.svelte";

  /** The message box of a chat, with the messages that wait, the pickers and the way to stop a turn. */
  let { chat }: { chat: ChatRow } = $props();

  const trust = new FolderTrust();
  const aheadStart = new AheadStart();
  let problem = $state<string | null>(null);
  let composer = $state<Composer>();
  /** Another program had the chat open when the message in the box was sent. */
  let isRefused = $state(false);
  let isTrying = $state(false);
  // A message box belongs to one chat for as long as it exists.
  // svelte-ignore state_referenced_locally
  const handover = new Handover(chat.id);

  const rows = $derived(helper.rows.chatRows(chat.id));
  const waiting = $derived(waitingMessages(chat, rows));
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

  /** The message stays in the box while another program has the chat open. */
  async function send(message: NewMessage, isOtherWay: boolean): Promise<boolean> {
    isRefused = false;
    const into_turn = (whileWorking.current === "now") !== isOtherWay;
    try {
      return await startTurn(() => helper.actions.sendPrompt(chat.id, { ...message, prompt_id: draftFor(chat.id).promptID(message), into_turn }));
    } catch (error) {
      if (!hasCode(error, "open_elsewhere")) throw error;
      isRefused = true;
      return false;
    }
  }

  function startAhead(): void {
    if (chat.state === "idle") aheadStart.ask(chat.id, () => helper.actions.wakeChat(chat.id));
  }

  /** Sends what the other program held up: the messages that wait, or the one in the box. */
  async function retry(): Promise<void> {
    isTrying = true;
    if (isHeldElsewhere) await run(release());
    else await composer?.submit();
    isTrying = false;
  }

  /** Closes the program that has the chat open, and then sends what it held up. */
  async function takeOver(holder: string): Promise<void> {
    isTrying = true;
    problem = null;
    try {
      await helper.actions.closeHolder(chat.id, holder);
    } catch (error) {
      isTrying = false;
      problem = `Not sent. ${describeProblem(error)}.`;
      return;
    }
    await retry();
  }

  async function copy(): Promise<void> {
    isTrying = true;
    const isMade = await chatCopies.make(chat);
    isTrying = false;
    if (isMade) await retry();
  }

  async function release(): Promise<void> {
    await startTurn(() => helper.actions.releaseQueue(chat.id));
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
    <TrustQuestion {trust} />
    {#if chatCopies.chatID === chat.id}
      <TrustQuestion trust={chatCopies.trust} />
      {#if chatCopies.problem}<p role="alert">{chatCopies.problem}</p>{/if}
    {/if}
    {#if isRefused || isHeldElsewhere}<OpenElsewhere chatID={chat.id} isBusy={isTrying} {retry} {copy} {takeOver} />{/if}
    <HandoverCard {handover} {agents} />
    {#if waiting}
      <Queue {waiting} release={() => run(release())} remove={promptID => run(helper.actions.removePrompt(chat.id, promptID))} />
    {/if}
    <Composer
      draftKey={chat.id}
      placeholder="Message {chat.agent ? agentNames[chat.agent] : ''}"
      commands={session?.commands ?? []}
      agent={chat.agent}
      folder={chat.folder}
      {hasFocus}
      lastMessage={lastMessage(chat, rows)}
      {send}
      ontyping={startAhead}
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

  .column {
    max-width: var(--chat-width);
    margin: 0 auto;
  }

  p {
    margin-bottom: 8px;
    padding: 0 14px;
    font-size: calc(13px * var(--text-scale));
    color: var(--text-secondary);

    @media (width < 720px) {
      font-size: calc(14px * var(--text-scale));
    }
  }
</style>
