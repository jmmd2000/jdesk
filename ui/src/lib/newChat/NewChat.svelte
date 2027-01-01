<script lang="ts">
  import { goto } from "$app/navigation";
  import { resolve } from "$app/paths";
  import AgentsNotice from "$lib/agents/AgentsNotice.svelte";
  import { newestChat } from "$lib/chats/folders";
  import { convertMode, modeOptions } from "$lib/chats/modes";
  import { agentNames } from "$lib/chats/labels";
  import type { PickedModel } from "$lib/chats/models";
  import { agentList } from "$lib/composer/agentList.svelte";
  import { AheadStart } from "$lib/composer/aheadStart";
  import Composer from "$lib/composer/Composer.svelte";
  import { draftFor } from "$lib/composer/drafts.svelte";
  import ModelPicker from "$lib/composer/ModelPicker.svelte";
  import OptionPicker from "$lib/composer/OptionPicker.svelte";
  import type { NewMessage } from "$lib/data/helperActions";
  import { helper } from "$lib/helper.svelte";
  import type { ProjectRow } from "$lib/messages/rows";
  import ProjectSummaryCard from "$lib/summaries/ProjectSummaryCard.svelte";
  import { ProjectSummaryView } from "$lib/summaries/projectSummary.svelte";
  import { helperSettings } from "$lib/settings/savedSettings.svelte";
  import { FolderTrust } from "$lib/trust/folderTrust.svelte";
  import TrustQuestion from "$lib/trust/TrustQuestion.svelte";
  import FolderPicker from "./FolderPicker.svelte";
  import { startingChoice } from "./startingChoice";

  /** `folder` is empty until one is picked, or taken from the newest chat. */
  let { folder, project, chooseFolder }: { folder: string; project?: ProjectRow; chooseFolder: (folder: string) => void } = $props();

  const draftKey = "new";
  const trust = new FolderTrust();
  const aheadStart = new AheadStart();
  let isTyping = $state(false);
  let picked = $state.raw<PickedModel | null>(null);
  let pickedEffort = $state<string | null>(null);
  let pickedMode = $state<string | null>(null);
  let isFolderOpen = $state(false);
  let problem = $state<string | null>(null);
  const projectSummary = new ProjectSummaryView();
  /** The project whose summary was taken off this chat. */
  let removedProjectID = $state<string | null>(null);

  const agents = $derived(agentList.agents);
  /** True while the list loads too. */
  const canStart = $derived(agents.length === 0 || agents.some(candidate => candidate.is_available));
  const settings = $derived(helperSettings.saved?.settings.new_chat);
  const picks = $derived({ model: picked, effort: pickedEffort, mode: pickedMode });
  const { agent, model, effort, mode } = $derived(startingChoice(agents, newestChat(helper.rows.listChats())?.agent, settings, picks));
  const choice = $derived(agents.find(candidate => candidate.agent === agent));

  const projectID = $derived(helperSettings.hasSummaries && project?.id !== removedProjectID ? project?.id : undefined);
  const summaryState = $derived(projectID === undefined ? undefined : projectSummary.of(projectID));

  $effect(() => {
    if (projectID !== undefined && helper.summariesVersion > 0) void projectSummary.load(projectID);
  });

  $effect(() => {
    if (helper.agentsVersion > 0) void loadAgents();
  });

  // Another choice after the first letter starts another agent.
  $effect(() => {
    if (isTyping) startAhead();
  });

  function startAhead(): void {
    isTyping = true;
    const choices = { folder, agent, model, effort, mode };
    if (folder !== "") aheadStart.ask(JSON.stringify(choices), () => helper.actions.prepareChat(choices));
  }

  async function loadAgents(): Promise<void> {
    problem = (await agentList.load()) ?? problem;
  }

  /** An open question is about the folder and agent that were picked before. */
  function dropQuestion(): void {
    trust.request?.answer(false);
  }

  function pickFolder(path: string): void {
    dropQuestion();
    chooseFolder(path);
  }

  function pickModel(model: PickedModel): void {
    if (model.agent !== agent) {
      dropQuestion();
      // Each agent has effort levels of its own.
      pickedEffort = null;
      pickedMode = pickedMode === null ? null : convertMode(agent, pickedMode, model.agent);
    }
    picked = model;
  }

  async function start(message: NewMessage): Promise<boolean> {
    if (folder === "") {
      isFolderOpen = true;
      return false;
    }
    const chat = { folder, agent, model, effort, mode, summary_id: summaryState?.summary?.id ?? null, ...message };
    // A first try that did arrive can change what a new chat starts with, so only what was typed and picked counts.
    const promptID = draftFor(draftKey).promptID({ ...message, folder, picked, pickedEffort, pickedMode, summary_id: chat.summary_id });
    const chatID = await trust.run(folder, agent, () => helper.actions.startChat({ ...chat, prompt_id: promptID }));
    if (chatID === null) return false;
    isTyping = false;
    await goto(resolve("/chat/[id]", { id: chatID }));
    return true;
  }
</script>

<div class="start">
  <div class="agents"><AgentsNotice {agents} /></div>
  {#if canStart}
    <div class="where"><FolderPicker {folder} bind:isOpen={isFolderOpen} choose={pickFolder} /></div>
    {#if summaryState && project}
      {#key project.id}<ProjectSummaryCard {project} current={summaryState} remove={() => (removedProjectID = project.id)} />{/key}
    {/if}
    <TrustQuestion {trust} />
    <Composer {draftKey} placeholder="What should {agentNames[agent]} do?" commands={choice?.commands ?? []} {agent} {folder} hasFocus send={start} ontyping={startAhead} bind:problem>
      {#snippet pickers()}
        <ModelPicker {agents} chosen={{ agent, model }} hasStarted={false} choose={pickModel} />
        <OptionPicker label="Effort" options={choice?.options.efforts ?? []} chosen={effort} suffix="effort" choose={value => (pickedEffort = value)} />
        <OptionPicker label="Mode" options={modeOptions(agent, choice?.options.modes ?? [])} chosen={mode} choose={value => (pickedMode = value)} />
      {/snippet}
    </Composer>
  {/if}
</div>

<style>
  .start {
    width: 100%;
    max-width: clamp(688px, 48cqw, 928px);
    margin: auto;
    padding: 24px 24px 140px;

    @media (width < 720px) {
      padding: 16px 16px 140px;
    }
  }

  .agents:not(:empty) {
    margin-bottom: 16px;
  }

  .where {
    margin-bottom: 12px;
    display: flex;
  }
</style>
