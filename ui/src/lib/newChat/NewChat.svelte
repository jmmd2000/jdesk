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
  import type { Agent, ProjectRow } from "$lib/messages/rows";
  import NoteCard from "$lib/notes/NoteCard.svelte";
  import { FolderTrust } from "$lib/trust/folderTrust.svelte";
  import TrustQuestion from "$lib/trust/TrustQuestion.svelte";
  import FolderPicker from "./FolderPicker.svelte";

  /** `folder` is empty until one is picked, or taken from the newest chat. */
  let { folder, project, chooseFolder }: { folder: string; project?: ProjectRow; chooseFolder: (folder: string) => void } = $props();

  const draftKey = "new";
  const trust = new FolderTrust();
  let picked = $state.raw<PickedModel | null>(null);
  let pickedEffort = $state<string | null>(null);
  let pickedMode = $state<string | null>(null);
  let isFolderOpen = $state(false);
  let problem = $state<string | null>(null);
  let removedNoteID = $state<string | null>(null);

  const agents = $derived(agentList.agents);
  const isAvailable = (agent: Agent | null | undefined) => agents.some(choice => choice.agent === agent && choice.is_available);
  const usualAgent = $derived(newestChat(helper.rows.listChats())?.agent);
  const agent = $derived(picked?.agent ?? (usualAgent && isAvailable(usualAgent) ? usualAgent : agents.find(choice => choice.is_available)?.agent) ?? "claude");
  const choice = $derived(agents.find(candidate => candidate.agent === agent));
  const model = $derived(picked ? picked.model : (choice?.model ?? null));
  const effort = $derived(pickedEffort ?? choice?.effort ?? null);
  const mode = $derived(pickedMode ?? choice?.mode ?? null);

  const latestNote = $derived(project && helper.rows.newestNote(candidate => candidate.project_id === project.id));
  const note = $derived(latestNote?.id === removedNoteID ? undefined : latestNote);

  $effect(() => {
    if (helper.agentsVersion > 0) void loadAgents();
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
    const chat = { folder, agent, model, effort, mode, note_id: note?.id ?? null, ...message };
    // A first try that did arrive can change what a new chat starts with, so only what was typed and picked counts.
    const promptID = draftFor(draftKey).promptID({ ...message, folder, picked, pickedEffort, pickedMode, note_id: chat.note_id });
    const chatID = await trust.run(folder, agent, () => helper.actions.startChat({ ...chat, prompt_id: promptID }));
    if (chatID === null) return false;
    await goto(resolve("/chat/[id]", { id: chatID }));
    return true;
  }
</script>

<div class="start">
  <div class="where"><FolderPicker {folder} bind:isOpen={isFolderOpen} choose={pickFolder} /></div>
  {#if note && project}<NoteCard {note} projectName={project.name} remove={() => (removedNoteID = note.id)} />{/if}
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
