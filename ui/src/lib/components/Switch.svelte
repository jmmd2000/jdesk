<script lang="ts">
  let { label, isOn, toggle }: { label: string; isOn: boolean; toggle: () => void } = $props();
</script>

<button type="button" role="switch" aria-label={label} aria-checked={isOn} onclick={toggle}><i></i></button>

<style>
  button {
    position: relative;
    flex: none;
    width: 32px;
    height: 20px;
    padding: 2px;
    border-radius: var(--radius-small);
    background: var(--border-strong);
    transition: background-color 120ms var(--ease);

    /* A finger needs more room than the switch takes. */
    &::before {
      content: "";
      position: absolute;
      inset: -12px -6px;
    }

    &[aria-checked="true"] {
      background: var(--primary);

      & i {
        transform: translateX(12px);
      }
    }
  }

  i {
    display: block;
    width: 16px;
    height: 16px;
    border-radius: 4px;
    background: var(--background);
    box-shadow: var(--shadow-small);
    transition: transform 120ms var(--ease);
  }
</style>
