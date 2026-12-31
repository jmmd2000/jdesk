<script lang="ts">
  import { goto } from "$app/navigation";
  import { resolve } from "$app/paths";
  import { newestChat } from "$lib/chats/folders";
  import { convertMode, modeOptions } from "$lib/chats/modes";
  import { agentNames } from "$lib/chats/labels";
  import type { PickedModel } from "$lib/chats/models";
  import { agentList } from "$lib/composer/agentList.svelte";
  import Composer from "$lib/composer/Composer.svelte";
  import { draftFor } from "$lib/composer/drafts.svelte";
  import ModelPicker from "$lib/composer/ModelPicker.svelte";
  import OptionPicker from "$lib/composer/OptionPicker.svelte";
  import type { NewMessage } from "$lib/data/helperActions";
  import { helper } from "$lib/helper.svelte";
  import type { ProjectRow } from "$lib/messages/rows";
  import SummaryCard from "$lib/summaries/SummaryCard.svelte";
  import { helperSettings } from "$lib/settings/savedSettings.svelte";
  import { FolderTrust } from "$lib/trust/folderTrust.svelte";
  import TrustQuestion from "$lib/trust/TrustQuestion.svelte";
  import FolderPicker from "./FolderPicker.svelte";
  import { startingChoice } from "./startingChoice";

  /** `folder` is empty until one is picked, or taken from the newest chat. */
  let { folder, project, chooseFolder }: { folder: string; project?: ProjectRow; chooseFolder: (folder: string) => void } = $props();

  const draftKey = "new";
  const trust = new FolderTrust();
  let picked = $state.raw<PickedModel | null>(null);
  let pickedEffort = $state<string | null>(null);
  let pickedMode = $state<string | null>(null);
  let isFolderOpen = $state(false);
  let problem = $state<string | null>(null);
  let removedSummaryID = $state<string | null>(null);

  const agents = $derived(agentList.agents);
  const settings = $derived(helperSettings.saved?.settings.new_chat);
  const picks = $derived({ model: picked, effort: pickedEffort, mode: pickedMode });
  const { agent, model, effort, mode } = $derived(startingChoice(agents, newestChat(helper.rows.listChats())?.agent, settings, picks));
  const choice = $derived(agents.find(candidate => candidate.agent === agent));

  const latestSummary = $derived(project && helper.rows.newestSummary(candidate => candidate.project_id === project.id));
  const summary = $derived(latestSummary?.id === removedSummaryID ? undefined : latestSummary);

  $effect(() => {
    if (helper.agentsVersion > 0) void loadAgents();
  });

  $effect(() => {
    if (helper.settingsVersion > 0 && helper.offers("settings")) void helperSettings.load();
  });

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
    const chat = { folder, agent, model, effort, mode, summary_id: summary?.id ?? null, ...message };
    // A first try that did arrive can change what a new chat starts with, so only what was typed and picked counts.
    const promptID = draftFor(draftKey).promptID({ ...message, folder, picked, pickedEffort, pickedMode, summary_id: chat.summary_id });
    const chatID = await trust.run(folder, agent, () => helper.actions.startChat({ ...chat, prompt_id: promptID }));
    if (chatID === null) return false;
    await goto(resolve("/chat/[id]", { id: chatID }));
    return true;
  }
</script>

<div class="start">
  <div class="where"><FolderPicker {folder} bind:isOpen={isFolderOpen} choose={pickFolder} /></div>
  {#if summary && project}<SummaryCard {summary} projectName={project.name} remove={() => (removedSummaryID = summary.id)} />{/if}
  <TrustQuestion {trust} />
  <Composer {draftKey} placeholder="What should {agentNames[agent]} do?" commands={choice?.commands ?? []} {agent} {folder} hasFocus send={start} bind:problem>
    {#snippet pickers()}
      <ModelPicker {agents} chosen={{ agent, model }} hasStarted={false} choose={pickModel} />
      <OptionPicker label="Effort" options={choice?.options.efforts ?? []} chosen={effort} suffix="effort" choose={value => (pickedEffort = value)} />
      <OptionPicker label="Mode" options={modeOptions(agent, choice?.options.modes ?? [])} chosen={mode} choose={value => (pickedMode = value)} />
    {/snippet}
  </Composer>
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

  .where {
    margin-bottom: 12px;
    display: flex;
  }
</style>
