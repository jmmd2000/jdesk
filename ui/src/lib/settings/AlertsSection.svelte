<script lang="ts">
  import Switch from "$lib/components/Switch.svelte";
  import type { AlertSettings } from "$lib/messages/replies";
  import { helperSettings } from "./savedSettings.svelte";
  import SettingRow from "./SettingRow.svelte";
  import SettingsSection from "./SettingsSection.svelte";

  let { chosen }: { chosen: AlertSettings } = $props();

  const kinds: { name: keyof AlertSettings; label: string }[] = [
    { name: "needs_answer", label: "Needs an answer" },
    { name: "finished", label: "Finished" },
    { name: "failed", label: "Failed or stalled" },
  ];

  function toggle(name: keyof AlertSettings): void {
    void helperSettings.change({ alerts: { ...chosen, [name]: !chosen[name] } });
  }
</script>

<SettingsSection title="Alerts">
  {#each kinds as { name, label } (name)}
    <SettingRow {label}><Switch {label} isOn={chosen[name]} toggle={() => toggle(name)} /></SettingRow>
  {/each}
</SettingsSection>
