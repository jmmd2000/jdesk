<script lang="ts">
  import Notice from "$lib/components/Notice.svelte";
  import Segments from "$lib/components/Segments.svelte";
  import ShortcutList from "$lib/components/ShortcutList.svelte";
  import Switch from "$lib/components/Switch.svelte";
  import { agentList } from "$lib/composer/agentList.svelte";
  import { helper } from "$lib/helper.svelte";
  import { loadingChoice, type LoadingChoice } from "$lib/loading/loadingChoice.svelte";
  import { whileWorking } from "$lib/preferences.svelte";
  import { screen } from "$lib/screen.svelte";
  import SetUpSection from "$lib/setUp/SetUpSection.svelte";
  import TopBar from "$lib/shell/TopBar.svelte";
  import { themeChoice, type Theme } from "$lib/theme.svelte";
  import AgentsSection from "./AgentsSection.svelte";
  import AlertsSection from "./AlertsSection.svelte";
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

  const waysWhileWorking: { value: "now" | "wait"; name: string }[] = [
    { value: "now", name: "Send now" },
    { value: "wait", name: "Wait for the turn" },
  ];

  const loadingChoices: { value: LoadingChoice; name: string }[] = [
    { value: "agent", name: "Agent" },
    { value: "tide", name: "Tide" },
    { value: "sand", name: "Sand" },
    { value: "mix", name: "Mix" },
  ];

  const saved = $derived(helperSettings.saved);
  const readsOlder = $derived(saved?.settings.read_older_chats ?? true);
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
      <SettingsSection title="Appearance">
        <SettingRow label="Theme"><Segments label="Theme" options={themes} value={themeChoice.current} onpick={theme => themeChoice.pick(theme)} /></SettingRow>
        <SettingRow label="Loading a chat"><Segments label="Loading a chat" options={loadingChoices} value={loadingChoice.current} onpick={choice => loadingChoice.pick(choice)} /></SettingRow>
      </SettingsSection>
      <AgentsSection hasSubagents={saved.settings.subagents_in_other_agents ?? true} />
      <AlertsSection chosen={saved.settings.alerts} />
      <SettingsSection title="Chats">
        <SettingRow label="While an agent works"><Segments label="While an agent works" options={waysWhileWorking} value={whileWorking.current} onpick={way => whileWorking.pick(way)} /></SettingRow>
        <LimitField label="Sleep after" unit="minutes" limit={saved.idle_minutes} most={minutesInWeek} change={idle_minutes => void helperSettings.change({ idle_minutes })} />
        <LimitField label="Awake at once" unit="chats" limit={saved.live_limit} most={20} change={live_limit => void helperSettings.change({ live_limit })} />
        <SettingRow label="Read older chats">
          {#if saved.older_chats}<span class="progress">{saved.older_chats.done} of {saved.older_chats.total}</span>{/if}
          <Switch label="Read older chats" isOn={readsOlder} toggle={() => void helperSettings.change({ read_older_chats: !readsOlder })} />
        </SettingRow>
        <SettingRow label="Keep the PC awake"
          ><Switch label="Keep the PC awake" isOn={saved.settings.keep_awake} toggle={() => void helperSettings.change({ keep_awake: !saved.settings.keep_awake })} /></SettingRow
        >
      </SettingsSection>
      <SummariesSection chosen={saved.settings.summaries} />
      <BackupsSection chosen={saved.settings.backup} backup={saved.backup} />
      {#if helper.offers("setUp")}<SetUpSection />{/if}
      {#if !screen.isPhone}<SettingsSection title="Shortcuts"><ShortcutList /></SettingsSection>{/if}
    {/if}
  </div>
</div>

<style>
  .scroller {
    flex: 1;
    min-height: 0;
    overflow: hidden auto;
  }

  .progress {
    font-variant-numeric: tabular-nums;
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
