<script lang="ts">
  interface Props {
    label: string;
    /** Null when there is no figure. */
    percent: number | null;
    /** The bar is full, also with no figure. */
    isFull?: boolean;
    isNear?: boolean;
    /** A line of detail, such as when it resets. */
    detail: string;
  }

  let { label, percent, isFull = false, isNear = false, detail }: Props = $props();

  const width = $derived(isFull ? 100 : Math.min(100, percent ?? 0));
</script>

<div class={{ isNear }}>
  <span class="label">{label}</span>
  <i><b style:width="{width}%"></b></i>
  <span class="number">{percent === null ? "" : `${percent}%`}</span>
  <span class="detail">{detail}</span>
</div>

<style>
  /* Narrow: the detail is under the bar. */
  div {
    padding: 4px 0;
    display: grid;
    grid-template-columns: 64px minmax(0, 1fr) 36px;
    column-gap: 10px;
    align-items: center;
    font-size: 13px;
    line-height: 18px;
    color: var(--text-secondary);

    @media (width < 720px) {
      font-size: 14px;
      line-height: 20px;
    }
  }

  .label {
    overflow-wrap: anywhere;
  }

  i {
    height: 4px;
    border-radius: 2px;
    background: var(--fill);
    overflow: hidden;
  }

  b {
    display: block;
    height: 100%;
    border-radius: 2px;
    background: var(--text-tertiary);
  }

  .number {
    text-align: right;
    font-variant-numeric: tabular-nums;
  }

  .detail {
    grid-column: 2 / -1;
    font-size: 12px;
    font-variant-numeric: tabular-nums;
    color: var(--text-tertiary);

    @media (width < 720px) {
      font-size: 13px;
    }
  }

  .isNear {
    & .label,
    & .number {
      font-weight: 500;
      color: var(--text);
    }

    & b {
      background: var(--warning);
    }
  }

  @container panel (width >= 520px) {
    div {
      min-height: 32px;
      grid-template-columns: 64px minmax(0, 1fr) 40px 128px;
      column-gap: 12px;
    }

    .detail {
      grid-column: auto;
      text-align: right;
      color: var(--text-secondary);
    }
  }
</style>
