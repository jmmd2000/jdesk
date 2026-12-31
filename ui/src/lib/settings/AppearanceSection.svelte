<script lang="ts">
  import Segments from "$lib/components/Segments.svelte";
  import Switch from "$lib/components/Switch.svelte";
  import { loadingChoice, type LoadingChoice } from "$lib/loading/loadingChoice.svelte";
  import { clouds, codeLines, density, motion, textSize } from "$lib/preferences.svelte";
  import { themeChoice, type Theme } from "$lib/theme.svelte";
  import PreferenceRow from "./PreferenceRow.svelte";
  import SettingRow from "./SettingRow.svelte";
  import SettingsSection from "./SettingsSection.svelte";

  const themes: { value: Theme; name: string }[] = [
    { value: "system", name: "System" },
    { value: "light", name: "Light" },
    { value: "dark", name: "Dark" },
  ];

  const loadingChoices: { value: LoadingChoice; name: string }[] = [
    { value: "agent", name: "Agent" },
    { value: "tide", name: "Tide" },
    { value: "sand", name: "Sand" },
    { value: "mix", name: "Mix" },
  ];
</script>

<SettingsSection title="Appearance">
  <SettingRow label="Theme"><Segments label="Theme" options={themes} value={themeChoice.current} onpick={theme => themeChoice.pick(theme)} /></SettingRow>
  <PreferenceRow
    label="Text size"
    preference={textSize}
    options={[
      { value: "small", name: "Small" },
      { value: "normal", name: "Normal" },
      { value: "large", name: "Large" },
      { value: "largest", name: "Largest" },
    ]}
  />
  <PreferenceRow
    label="Density"
    preference={density}
    options={[
      { value: "comfortable", name: "Comfortable" },
      { value: "compact", name: "Compact" },
    ]}
  />
  <PreferenceRow
    label="Long lines in code"
    preference={codeLines}
    options={[
      { value: "scroll", name: "Scroll" },
      { value: "wrap", name: "Wrap" },
    ]}
  />
  <PreferenceRow
    label="Motion"
    preference={motion}
    options={[
      { value: "system", name: "System" },
      { value: "off", name: "Off" },
    ]}
  />
  <SettingRow label="Background clouds"><Switch label="Background clouds" isOn={clouds.current === "on"} toggle={() => clouds.pick(clouds.current === "on" ? "off" : "on")} /></SettingRow>
  <SettingRow label="Loading a chat"><Segments label="Loading a chat" options={loadingChoices} value={loadingChoice.current} onpick={choice => loadingChoice.pick(choice)} /></SettingRow>
</SettingsSection>
