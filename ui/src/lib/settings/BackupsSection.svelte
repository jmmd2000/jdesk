<script lang="ts">
  import TurnStatus from "$lib/chat/TurnStatus.svelte";
  import { formatClockTime, formatWhen, isToday } from "$lib/chats/times";
  import { clock } from "$lib/clock.svelte";
  import Button from "$lib/components/Button.svelte";
  import Notice from "$lib/components/Notice.svelte";
  import Switch from "$lib/components/Switch.svelte";
  import { describeProblem } from "$lib/data/problems";
  import { helper } from "$lib/helper.svelte";
  import type { BackupState, Settings } from "$lib/messages/replies";
  import BackupFolderForm from "./BackupFolderForm.svelte";
  import { helperSettings } from "./savedSettings.svelte";
  import SettingRow from "./SettingRow.svelte";
  import SettingsSection from "./SettingsSection.svelte";

  let { chosen, backup }: { chosen: Settings["backup"]; backup: BackupState } = $props();

  let isEditing = $state(false);
  /** The folder before the last change here. */
  let oldFolder = $state<string | null>(null);
  let refused = $state<string | null>(null);
  /** Who else can open the folder. Null when that can't be told, and empty until it is known. */
  let others = $state.raw<string[] | null>([]);

  const last = $derived(chosen.is_on ? describeLast(backup.last_at) : "Off");
  const failure = $derived(refused ?? (backup.failed_at === null ? undefined : `The last backup failed: ${backup.problem ?? "the log has the reason"}`));
  const folderNotes = $derived([
    ...(backup.variable ? [`Set by ${backup.variable}`] : []),
    ...(backup.is_elsewhere ? [] : ["On the same disk as the chats"]),
    ...(others === null ? ["Who can open it is not known"] : []),
    ...(others && others.length > 0 ? [`${others.join(", ")} can open it too`] : []),
  ]);
  const amounts = new Intl.NumberFormat("en-IE", { maximumFractionDigits: 1 });

  $effect(() => {
    void backup.folder;
    others = [];
    if (backup.is_there && backup.is_elsewhere) void loadAccess();
  });

  async function loadAccess(): Promise<void> {
    const { folder } = backup;
    try {
      const found = await helper.actions.readBackupAccess();
      if (backup.folder === folder) others = found;
    } catch (error) {
      console.warn("Who can open the backup folder didn't load", error);
    }
  }

  function describeLast(time: number | null): string {
    if (time === null) return "None yet";
    return isToday(time, clock.now) ? `Today ${formatClockTime(time)}` : `${formatWhen(time, clock.now)} ${formatClockTime(time)}`;
  }

  function describeSize(bytes: number): string {
    const megabytes = bytes / 1024 ** 2;
    return megabytes < 1000 ? `${amounts.format(megabytes)} MB` : `${amounts.format(megabytes / 1024)} GB`;
  }

  async function backUp(): Promise<void> {
    refused = null;
    try {
      await helper.actions.backUp();
    } catch (error) {
      refused = `Not started. ${describeProblem(error)}`;
    }
  }

  function handleSaved(old: string | null): void {
    isEditing = false;
    oldFolder = old;
    // Who can open the same folder can be another answer now.
    if (old === null) void loadAccess();
  }
</script>

<SettingsSection title="Backups">
  {#if !backup.is_there}<Notice title="No backup folder">{backup.folder} isn't there. No backup is made until it is back.</Notice>{/if}
  <SettingRow label="Daily backup">
    <Switch label="Daily backup" isOn={chosen.is_on} toggle={() => void helperSettings.change({ backup: { is_on: !chosen.is_on } })} />
  </SettingRow>
  <SettingRow label="Last">
    {#if backup.is_running}
      <TurnStatus label="Backing up" tone="accent" />
    {:else}
      <span>{last}</span>
      <Button onclick={backUp}>Back up now</Button>
    {/if}
  </SettingRow>
  {#if failure}<p role="alert">{failure}</p>{/if}
  {#if isEditing}
    <BackupFolderForm folder={backup.is_elsewhere ? backup.folder : ""} close={() => (isEditing = false)} saved={handleSaved} />
  {:else}
    <SettingRow label="Folder">
      <span>{backup.folder}</span>
      {#if !backup.variable}<Button onclick={() => (isEditing = true)}>Change</Button>{/if}
    </SettingRow>
    {#each folderNotes as note (note)}<p>{note}</p>{/each}
    {#if oldFolder}<p>The old backups stay in {oldFolder}</p>{/if}
  {/if}
  <SettingRow label="Size">{describeSize(backup.bytes)}</SettingRow>
  <SettingRow label="Free space">{backup.free_bytes === null ? "Not known" : describeSize(backup.free_bytes)}</SettingRow>
</SettingsSection>

<style>
  p {
    font-size: calc(12px * var(--text-scale));
    overflow-wrap: anywhere;
    color: var(--text-tertiary);

    &[role="alert"] {
      color: var(--text-secondary);
    }
  }
</style>
