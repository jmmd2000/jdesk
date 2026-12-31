<script lang="ts">
  import { agentNames } from "$lib/chats/labels";
  import { favouriteKey, modelGroups, modelName, splitFavourites, type ModelGroup, type PickedModel } from "$lib/chats/models";
  import AgentMark from "$lib/components/AgentMark.svelte";
  import type { MenuItem } from "$lib/components/Menu.svelte";
  import Picker from "$lib/components/Picker.svelte";
  import { helper } from "$lib/helper.svelte";
  import type { AgentChoice } from "$lib/messages/replies";
  import type { Agent } from "$lib/messages/rows";
  import { favouriteModels } from "./favouriteModels.svelte";

  interface Props {
    agents: AgentChoice[];
    chosen: PickedModel;
    /** A chat that has started is handed over when a model of another agent is picked. */
    hasStarted: boolean;
    choose: (picked: PickedModel) => void;
  }

  /** Lists the favourites, then every other model under the agent that runs it. The model decides the agent. */
  let { agents, chosen, hasStarted, choose }: Props = $props();

  const name = $derived(modelName(agents, chosen));
  const pickable = $derived(hasStarted && !helper.offers("handover") ? agents.filter(choice => choice.agent === chosen.agent) : agents);
  const split = $derived(splitFavourites(modelGroups(pickable, chosen, hasStarted), favouriteModels.keys));
  const items = $derived<MenuItem[]>([
    ...(split.favourites.length > 0 ? [{ type: "heading", label: "Favourites" } as const] : []),
    ...split.favourites.map(({ agent, note, model }) => ({ ...modelItem(agent, model), agent, note })),
    ...split.groups.flatMap(group => [{ type: "heading", label: agentNames[group.agent], agent: group.agent, note: group.note } as const, ...group.models.map(model => modelItem(group.agent, model))]),
  ]);

  function modelItem(agent: Agent, { value, name, isChosen }: ModelGroup["models"][number]): Extract<MenuItem, { type: "choice" }> {
    const key = value === null ? null : favouriteKey(agent, value);
    const favourite = key === null ? undefined : { isOn: favouriteModels.keys.has(key), toggle: () => favouriteModels.toggle(key) };
    return { type: "choice", label: name, isChosen, favourite, choose: () => choose({ agent, model: value }) };
  }
</script>

<Picker label="Model: {name}, {agentNames[chosen.agent]}" menuLabel="Model" {items} side="above" size="medium" isWide><AgentMark agent={chosen.agent} /><span>{name}</span></Picker>

<style>
  span {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }
</style>
