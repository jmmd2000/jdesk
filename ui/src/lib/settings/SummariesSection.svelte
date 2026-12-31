<script lang="ts">
  import Switch from "$lib/components/Switch.svelte";
  import type { SummarySettings } from "$lib/messages/replies";
  import { helperSettings } from "./savedSettings.svelte";
  import SettingsSection from "./SettingsSection.svelte";

  let { chosen }: { chosen: SummarySettings } = $props();

  function change(changed: Partial<SummarySettings>): void {
    void helperSettings.change({ summaries: { ...chosen, ...changed } });
  }
</script>

<SettingsSection title="Summaries">
  {#snippet action()}<Switch label="Summaries" isOn={chosen.is_on} toggle={() => change({ is_on: !chosen.is_on })} />{/snippet}
</SettingsSection>
