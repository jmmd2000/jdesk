<script lang="ts">
  import type { Limit } from "$lib/messages/replies";
  import SettingRow from "./SettingRow.svelte";

  interface Props {
    label: string;
    unit: string;
    /** What counts now. */
    limit: Limit;
    most: number;
    change: (value: number) => void;
  }

  /** A number that the user sets, unless an environment variable does. */
  let { label, unit, limit, most, change }: Props = $props();

  function handleChange(event: Event & { currentTarget: HTMLInputElement }): void {
    const field = event.currentTarget;
    if (field.value !== "" && field.checkValidity()) change(field.valueAsNumber);
    else field.value = String(limit.value);
  }
</script>

<SettingRow {label} note={limit.variable ? `Set by ${limit.variable}` : undefined}>
  {#if limit.variable}
    <span>{limit.value} {unit}</span>
  {:else}
    <input type="number" aria-label={label} min="1" max={most} step="1" required value={limit.value} onchange={handleChange} />
    <span>{unit}</span>
  {/if}
</SettingRow>

<style>
  input {
    width: 72px;
    height: 28px;
    padding: 0 8px;
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-small);
    background: var(--background);
    font-size: calc(13px * var(--text-scale));
    font-variant-numeric: tabular-nums;
    text-align: right;
    color: var(--text);
    appearance: textfield;

    &::-webkit-inner-spin-button {
      display: none;
    }

    @media (width < 720px) {
      height: 44px;
      font-size: calc(16px * var(--text-scale));
    }
  }
</style>
