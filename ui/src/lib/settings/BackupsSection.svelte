<script lang="ts">
  import { clock } from "$lib/clock.svelte";
  import { formatClockTime, formatWhen, isToday } from "$lib/chats/times";
  import type { BackupState } from "$lib/messages/replies";
  import SettingRow from "./SettingRow.svelte";
  import SettingsSection from "./SettingsSection.svelte";

  let { backup }: { backup: BackupState } = $props();

  const last = $derived(describeLast(backup.last_at));
  const gigabytes = new Intl.NumberFormat("en-IE", { maximumFractionDigits: 1 });

  function describeLast(time: number | null): string {
    if (time === null) return "None yet";
    return isToday(time, clock.now) ? `Today ${formatClockTime(time)}` : `${formatWhen(time, clock.now)} ${formatClockTime(time)}`;
  }
</script>

<SettingsSection title="Backups">
  <SettingRow label="Last" note={backup.failed_at === null ? undefined : "The newest try failed"}>{last}</SettingRow>
  <SettingRow label="Folder" note={backup.is_elsewhere ? undefined : "On the same disk as the chats"}>{backup.folder}</SettingRow>
  <SettingRow label="Free space">{backup.free_bytes === null ? "No such folder" : `${gigabytes.format(backup.free_bytes / 1024 ** 3)} GB`}</SettingRow>
</SettingsSection>
