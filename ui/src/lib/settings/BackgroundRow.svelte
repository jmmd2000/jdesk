<script lang="ts">
  import Switch from "$lib/components/Switch.svelte";
  import { describeProblem } from "$lib/data/problems";
  import { helper } from "$lib/helper.svelte";
  import type { Background } from "$lib/messages/replies";
  import SettingRow from "./SettingRow.svelte";

  const label = "Keep jdesk running in the background";

  /** Null until Windows has said how it is. */
  let background = $state.raw<Background | null>(null);
  /** What the switch goes to, while Windows is at it. */
  let turnsTo = $state<boolean | null>(null);
  let refused = $state<string | null>(null);
  const note = $derived.by(() => {
    if (turnsTo === null) return "Starts at sign-in. Chats go on with no window open";
    return turnsTo ? "Turning on" : "Turning off";
  });
  const problem = $derived(turnsTo === null ? (refused ?? background?.problem) : null);

  $effect(() => {
    if (helper.readyConnection > 0) void ask(() => helper.actions.readBackground());
  });

  async function ask(request: () => Promise<Background>): Promise<void> {
    refused = null;
    try {
      background = await request();
    } catch (error) {
      refused = describeProblem(error);
    }
  }

  async function toggle(): Promise<void> {
    if (!background || turnsTo !== null) return;
    const isOn = !background.is_on;
    turnsTo = isOn;
    await ask(() => helper.actions.turnBackground(isOn));
    turnsTo = null;
  }
</script>

<SettingRow {label} {note}>
  {#if background}<Switch {label} isOn={turnsTo ?? background.is_on} {toggle} />{/if}
</SettingRow>
{#if problem}<p role="alert">{problem}</p>{/if}

<style>
  p {
    font-size: calc(12px * var(--text-scale));
    overflow-wrap: anywhere;
    color: var(--text-secondary);
  }
</style>
