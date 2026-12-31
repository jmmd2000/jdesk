<script lang="ts" generics="Value extends string">
  interface Props {
    /** What is picked, for a screen reader. */
    label: string;
    options: { value: Value; name: string }[];
    value: Value;
    onpick: (value: Value) => void;
  }

  /** A few choices side by side, of which one is picked. */
  let { label, options, value, onpick }: Props = $props();
</script>

<div role="group" aria-label={label}>
  {#each options as option (option.value)}
    <button type="button" aria-pressed={option.value === value} onclick={() => onpick(option.value)}>{option.name}</button>
  {/each}
</div>

<style>
  div {
    flex: none;
    padding: 2px;
    border-radius: var(--radius-small);
    background: var(--fill);
    display: flex;
    gap: 2px;
  }

  button {
    height: 24px;
    padding: 0 10px;
    border-radius: var(--radius-tiny);
    font-size: calc(13px * var(--text-scale));
    font-weight: 500;
    color: var(--text-secondary);
    transition: color 120ms var(--ease);

    &:hover {
      color: var(--text);
    }

    &[aria-pressed="true"] {
      background: var(--background);
      color: var(--text);
    }

    @media (width < 720px) {
      height: 40px;
      padding: 0 8px;
    }
  }
</style>
