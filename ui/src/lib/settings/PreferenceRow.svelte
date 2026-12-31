<script lang="ts" generics="Value extends string">
  import Segments from "$lib/components/Segments.svelte";
  import type { Preference } from "$lib/preferences.svelte";
  import SettingRow from "./SettingRow.svelte";

  /** A setting that this browser keeps, with its few choices side by side. */
  let { label, preference, options }: { label: string; preference: Preference<Value>; options: { value: Value; name: string }[] } = $props();
</script>

<SettingRow {label}><Segments {label} {options} value={preference.current} onpick={value => preference.pick(value)} /></SettingRow>
