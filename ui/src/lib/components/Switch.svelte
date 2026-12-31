<script lang="ts">
  import SwitchMark from "./SwitchMark.svelte";

  let { label, isOn, toggle }: { label: string; isOn: boolean; toggle: () => void } = $props();
</script>

<button type="button" role="switch" aria-label={label} aria-checked={isOn} onclick={toggle}><SwitchMark {isOn} /></button>

<style>
  button {
    position: relative;
    flex: none;
    border-radius: var(--radius-small);

    /* A finger needs more room than the switch takes. */
    &::before {
      content: "";
      position: absolute;
      inset: -12px -6px;
    }
  }
</style>
