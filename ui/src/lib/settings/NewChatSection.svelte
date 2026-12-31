<script lang="ts">
  import { modeNames, sharedModes } from "$lib/chats/modes";
  import { agentList } from "$lib/composer/agentList.svelte";
  import ModelPicker from "$lib/composer/ModelPicker.svelte";
  import OptionPicker from "$lib/composer/OptionPicker.svelte";
  import type { NewChatSettings } from "$lib/messages/replies";
  import { helperSettings } from "./savedSettings.svelte";
  import SettingRow from "./SettingRow.svelte";
  import SettingsSection from "./SettingsSection.svelte";

  let { chosen }: { chosen: NewChatSettings } = $props();

  const asLast = "Same as last chat";
  const efforts = $derived(agentList.agents.find(({ agent }) => agent === chosen.model?.agent)?.options.efforts ?? []);

  function change(changed: Partial<NewChatSettings>): void {
    void helperSettings.change({ new_chat: { ...chosen, ...changed } });
  }
</script>

<SettingsSection title="New chats">
  <SettingRow label="Model">
    <!-- An effort level belongs to a model. -->
    <ModelPicker
      agents={agentList.agents}
      chosen={chosen.model}
      usual={{ label: asLast, choose: () => change({ model: null, effort: null }) }}
      hasStarted={false}
      side="below"
      isAtEnd
      choose={model => change({ model, effort: null })}
    />
  </SettingRow>
  {#if efforts.length > 0}
    <SettingRow label="Effort">
      <OptionPicker label="Effort" options={[{ value: "", name: asLast }, ...efforts]} chosen={chosen.effort ?? ""} side="below" isAtEnd choose={effort => change({ effort: effort || null })} />
    </SettingRow>
  {/if}
  <SettingRow label="Mode">
    <OptionPicker
      label="Mode"
      options={sharedModes.map(value => ({ value, name: modeNames[value] }))}
      chosen={chosen.mode}
      side="below"
      isAtEnd
      choose={value => change({ mode: sharedModes.find(mode => mode === value) })}
    />
  </SettingRow>
</SettingsSection>
