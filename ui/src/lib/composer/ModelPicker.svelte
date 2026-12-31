<script lang="ts">
  import { agentNames } from "$lib/chats/labels";
  import { modelGroups, modelName, type PickedModel } from "$lib/chats/models";
  import AgentMark from "$lib/components/AgentMark.svelte";
  import type { MenuItem } from "$lib/components/Menu.svelte";
  import Picker from "$lib/components/Picker.svelte";
  import { helper } from "$lib/helper.svelte";
  import type { AgentChoice } from "$lib/messages/replies";

  interface Props {
    agents: AgentChoice[];
    chosen: PickedModel;
    /** A chat that has started is handed over when a model of another agent is picked. */
    hasStarted: boolean;
    choose: (picked: PickedModel) => void;
  }

  /** Lists every model under the agent that runs it. The model decides the agent. */
  let { agents, chosen, hasStarted, choose }: Props = $props();

  const name = $derived(modelName(agents, chosen));
  const pickable = $derived(hasStarted && !helper.offers("handover") ? agents.filter(choice => choice.agent === chosen.agent) : agents);
  const items = $derived(
    modelGroups(pickable, chosen, hasStarted).flatMap((group): MenuItem[] => [
      { type: "heading", label: agentNames[group.agent], agent: group.agent, note: group.note },
      ...group.models.map((model): MenuItem => ({
        ...{ type: "choice", label: model.name, isChosen: model.isChosen },
        choose: () => choose({ agent: group.agent, model: model.value }),
      })),
    ])
  );
</script>

<Picker label="Model: {name}, {agentNames[chosen.agent]}" menuLabel="Model" {items} side="above" size="medium" isWide><AgentMark agent={chosen.agent} /><span>{name}</span></Picker>

<style>
  span {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }
</style>
