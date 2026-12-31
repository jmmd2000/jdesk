<script lang="ts">
  interface Props {
    label: string;
    /** Null when there is no figure. */
    percent: number | null;
    /** The bar is full, also with no figure. */
    isFull?: boolean;
    isNear?: boolean;
    /** Such as when it resets. */
    detail: string;
    /** A mark on the bar, in percent, with what it means. */
    mark?: { percent: number; label: string } | null;
  }

  /** The bar has the colour of the agent it is about, from `--agent-colour`. */
  let { label, percent, isFull = false, isNear = false, detail, mark = null }: Props = $props();

  const width = $derived(isFull ? 100 : Math.min(100, percent ?? 0));
</script>

<div class={{ isNear }}>
  <p>
    <span class="label">{label}</span><span class="detail">{detail}</span>{#if percent !== null}<b>{percent}%</b>{/if}
  </p>
  <div class="bar">
    <i style:width="{width}%"></i>{#if mark}<span class="mark" style:left="{mark.percent}%" title={mark.label}></span>{/if}
  </div>
</div>

<style>
  p {
    display: flex;
    align-items: baseline;
    gap: 8px;
    font-size: calc(13px * var(--text-scale));
    line-height: calc(20px * var(--text-scale));
    white-space: nowrap;

    @media (width < 720px) {
      font-size: calc(14px * var(--text-scale));
    }
  }

  .label {
    color: var(--text-secondary);
  }

  .detail {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    font-size: calc(12px * var(--text-scale));
    font-variant-numeric: tabular-nums;
    color: var(--text-tertiary);

    @media (width < 720px) {
      font-size: calc(13px * var(--text-scale));
    }
  }

  b {
    margin-left: auto;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
    color: var(--text);
  }

  .bar {
    position: relative;
    height: 6px;
    margin-top: 6px;
    border-radius: 3px;
    background: var(--border);
  }

  i {
    display: block;
    min-width: 6px;
    height: 100%;
    border-radius: 3px;
    background: var(--agent-colour, var(--accent));
    transition:
      width 700ms var(--ease),
      background-color 700ms var(--ease);
  }

  .mark {
    position: absolute;
    top: -3px;
    width: 2px;
    height: 12px;
    margin-left: -1px;
    border-radius: 1px;
    background: var(--text-secondary);
  }

  .isNear i {
    background: var(--nearly-full);
  }
</style>
