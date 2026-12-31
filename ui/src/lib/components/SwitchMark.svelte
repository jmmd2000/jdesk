<script lang="ts">
  /** What a switch looks like. The control around it says what it does. */
  let { isOn }: { isOn: boolean } = $props();
</script>

<span class={{ isOn }}><i></i></span>

<style>
  span {
    flex: none;
    display: block;
    width: 32px;
    height: 20px;
    padding: 2px;
    border-radius: var(--radius-small);
    background: var(--border-strong);
    transition: background-color 120ms var(--ease);

    &.isOn {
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
