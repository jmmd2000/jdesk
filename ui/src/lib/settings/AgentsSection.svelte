<script lang="ts">
  import AgentRow from "$lib/agents/AgentRow.svelte";
  import Switch from "$lib/components/Switch.svelte";
  import { agentList } from "$lib/composer/agentList.svelte";
  import { helperSettings } from "./savedSettings.svelte";
  import SettingRow from "./SettingRow.svelte";
  import SettingsSection from "./SettingsSection.svelte";

  let { hasSubagents }: { hasSubagents: boolean } = $props();

  let problem = $state<string | null>(null);
</script>

<SettingsSection title="Agents">
  <ul>
    {#each agentList.agents as choice (choice.agent)}<AgentRow {choice} report={found => (problem = found)} />{/each}
  </ul>
  <SettingRow label="Subagents in other agents">
    <Switch label="Subagents in other agents" isOn={hasSubagents} toggle={() => void helperSettings.change({ subagents_in_other_agents: !hasSubagents })} />
  </SettingRow>
  {#if problem}<p role="alert">{problem}</p>{/if}
</SettingsSection>

<style>
  p {
    font-size: calc(13px * var(--text-scale));
    font-weight: 500;
  }
</style>
