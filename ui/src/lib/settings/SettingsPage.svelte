<script lang="ts">
  import Notice from "$lib/components/Notice.svelte";
  import Segments from "$lib/components/Segments.svelte";
  import { agentList } from "$lib/composer/agentList.svelte";
  import { helper } from "$lib/helper.svelte";
  import TopBar from "$lib/shell/TopBar.svelte";
  import { themeChoice, type Theme } from "$lib/theme.svelte";
  import AgentsSection from "./AgentsSection.svelte";
  import BackupsSection from "./BackupsSection.svelte";
  import LimitField from "./LimitField.svelte";
  import NewChatSection from "./NewChatSection.svelte";
  import { helperSettings } from "./savedSettings.svelte";
  import ServersSection from "./ServersSection.svelte";
  import SettingRow from "./SettingRow.svelte";
  import SettingsSection from "./SettingsSection.svelte";
  import SummariesSection from "./SummariesSection.svelte";

  const minutesInWeek = 7 * 24 * 60;
  const themes: { value: Theme; name: string }[] = [
    { value: "system", name: "System" },
    { value: "light", name: "Light" },
    { value: "dark", name: "Dark" },
  ];

  const saved = $derived(helperSettings.saved);
  let agentProblem = $state<string | null>(null);
  const problem = $derived(helperSettings.problem ?? agentProblem);

  $effect(() => {
    if (helper.settingsVersion > 0) void helperSettings.loadServers();
  });

  $effect(() => {
    if (helper.agentsVersion > 0) void agentList.load().then(found => (agentProblem = found));
  });
</script>

<TopBar title="Settings" />
<div class="scroller">
  <div class="page">
    {#if problem}<Notice title="Settings">{problem}</Notice>{/if}
    {#if saved}
      <NewChatSection chosen={saved.settings.new_chat} />
      {#if helperSettings.servers}<ServersSection servers={helperSettings.servers} />{/if}
      <SummariesSection chosen={saved.settings.summaries} />
      <SettingsSection title="Appearance">
        <SettingRow label="Theme"><Segments label="Theme" options={themes} value={themeChoice.current} onpick={theme => themeChoice.pick(theme)} /></SettingRow>
      </SettingsSection>
      <AgentsSection />
      <SettingsSection title="Chats">
        <LimitField label="Sleep after" unit="minutes" limit={saved.idle_minutes} most={minutesInWeek} change={idle_minutes => void helperSettings.change({ idle_minutes })} />
        <LimitField label="Awake at once" unit="chats" limit={saved.live_limit} most={20} change={live_limit => void helperSettings.change({ live_limit })} />
      </SettingsSection>
      <BackupsSection chosen={saved.settings.backup} backup={saved.backup} />
    {/if}
  </div>
</div>

<style>
  .scroller {
    flex: 1;
    min-height: 0;
    overflow: hidden auto;
  }

  .page {
    max-width: 688px;
    margin: 0 auto;
    padding: 32px 24px 96px;
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 40px;

    @media (width < 720px) {
      padding: 24px 16px 64px;
      gap: 32px;
    }
  }
</style>
