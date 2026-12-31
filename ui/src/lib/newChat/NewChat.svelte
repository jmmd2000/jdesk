<script lang="ts">
  import { goto } from "$app/navigation";
  import { resolve } from "$app/paths";
  import { newestChat } from "$lib/chats/folders";
  import { agentNames } from "$lib/chats/labels";
  import AgentMark from "$lib/components/AgentMark.svelte";
  import type { MenuItem } from "$lib/components/Menu.svelte";
  import Picker from "$lib/components/Picker.svelte";
  import Composer from "$lib/composer/Composer.svelte";
  import ModePicker from "$lib/composer/ModePicker.svelte";
  import { describeProblem } from "$lib/data/problems";
  import { helper } from "$lib/helper.svelte";
  import type { AgentChoice } from "$lib/messages/replies";
  import type { Agent } from "$lib/messages/rows";
  import { FolderTrust } from "$lib/trust/folderTrust.svelte";
  import TrustQuestion from "$lib/trust/TrustQuestion.svelte";
  import FolderPicker from "./FolderPicker.svelte";

  /** `folder` is empty until one is picked, or taken from the newest chat. */
  let { folder, chooseFolder }: { folder: string; chooseFolder: (folder: string) => void } = $props();

  const trust = new FolderTrust();
  let agents = $state.raw<AgentChoice[]>([]);
  let pickedAgent = $state<Agent | null>(null);
  let pickedMode = $state<string | null>(null);
  let isFolderOpen = $state(false);
  let problem = $state<string | null>(null);

  const isAvailable = (agent: Agent | null | undefined) => agents.some(choice => choice.agent === agent && choice.is_available);
  const usualAgent = $derived(newestChat(helper.rows.listChats())?.agent);
  const agent = $derived(pickedAgent ?? (usualAgent && isAvailable(usualAgent) ? usualAgent : agents.find(choice => choice.is_available)?.agent) ?? "claude");
  const choice = $derived(agents.find(candidate => candidate.agent === agent));
  const mode = $derived(pickedMode ?? choice?.mode ?? null);

  const agentItems = $derived(
    agents.map((candidate): MenuItem => ({
      ...{ type: "choice", label: agentNames[candidate.agent], isChosen: candidate.agent === agent },
      ...{ isDisabled: !candidate.is_available, note: candidate.is_available ? undefined : "Not installed" },
      choose: () => pickAgent(candidate.agent),
    }))
  );

  $effect(() => {
    if (helper.status === "ready") void loadAgents();
  });

  async function loadAgents(): Promise<void> {
    try {
      agents = await helper.actions.listAgents();
    } catch (error) {
      problem = `The agents didn't load. ${describeProblem(error)}.`;
    }
  }

  /** An open question is about the folder and agent that were picked before. */
  function dropQuestion(): void {
    trust.request?.answer(false);
  }

  function pickFolder(picked: string): void {
    dropQuestion();
    chooseFolder(picked);
  }

  function pickAgent(picked: Agent): void {
    dropQuestion();
    pickedAgent = picked;
    // Each agent has modes of its own.
    pickedMode = null;
  }

  async function start(text: string): Promise<boolean> {
    if (folder === "") {
      isFolderOpen = true;
      return false;
    }
    const chat = { folder, agent, mode, text };
    const chatID = await trust.run(folder, agent, () => helper.actions.startChat(chat));
    if (chatID === null) return false;
    await goto(resolve("/chat/[id]", { id: chatID }));
    return true;
  }
</script>

<div class="start">
  <div class="where"><FolderPicker {folder} bind:isOpen={isFolderOpen} choose={pickFolder} /></div>
  <TrustQuestion {trust} />
  <Composer draftKey="new" placeholder="What should {agentNames[agent]} do?" hasFocus send={start} bind:problem>
    {#snippet pickers()}
      <Picker label="Agent: {agentNames[agent]}" menuLabel="Agent" items={agentItems} side="above" size="medium"><AgentMark {agent} />{agentNames[agent]}</Picker>
      <ModePicker modes={choice?.modes ?? []} chosen={mode} choose={picked => (pickedMode = picked)} />
    {/snippet}
  </Composer>
</div>

<style>
  .start {
    width: 100%;
    max-width: 688px;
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
