<script lang="ts">
  import { agentList } from "$lib/composer/agentList.svelte";
  import ModelPicker from "$lib/composer/ModelPicker.svelte";
  import Switch from "$lib/components/Switch.svelte";
  import type { SummarySettings } from "$lib/messages/replies";
  import { helperSettings } from "./savedSettings.svelte";
  import SettingRow from "./SettingRow.svelte";
  import SettingsSection from "./SettingsSection.svelte";

  let { chosen }: { chosen: SummarySettings } = $props();

  function change(changed: Partial<SummarySettings>): void {
    void helperSettings.change({ summaries: { ...chosen, ...changed } });
  }
</script>

<SettingsSection title="Summaries">
  {#snippet action()}<Switch label="Summaries" isOn={chosen.is_on} toggle={() => change({ is_on: !chosen.is_on })} />{/snippet}
  {#if chosen.is_on}
    <SettingRow label="Summary model" note="The chat's text goes to its vendor">
      <ModelPicker agents={agentList.agents} chosen={chosen.model} hasStarted={false} side="below" isAtEnd choose={model => change({ model })} />
    </SettingRow>
    <SettingRow label="Automatic" note="When a chat goes to sleep. Uses the plan">
      <Switch label="Automatic" isOn={chosen.is_automatic} toggle={() => change({ is_automatic: !chosen.is_automatic })} />
    </SettingRow>
  {/if}
</SettingsSection>
