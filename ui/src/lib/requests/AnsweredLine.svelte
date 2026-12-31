<script lang="ts">
  import Icon, { type IconName } from "$lib/components/Icon.svelte";

  interface Props {
    icon: IconName;
    text: string;
    /** The text is a command or a file. */
    isCode: boolean;
    outcome: string;
    isRefused: boolean;
    /** Someone answered in this window too, after the answer that counted. */
    isLate: boolean;
  }

  /** What is left in the thread of an approval or a question that has its answer. */
  let { icon, text, isCode, outcome, isRefused, isLate }: Props = $props();
</script>

<div>
  <Icon name={icon} />
  <span class={["text", { isCode }]}>{text}</span>
  <span class="outcome">{isLate ? `${outcome} in another window` : outcome}</span>
  <Icon name={isRefused ? "close" : "check"} />
</div>

<style>
  div {
    height: 28px;
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: calc(13px * var(--text-scale));
    color: var(--text-secondary);
    animation: land 220ms var(--ease);

    & > :global(svg) {
      color: var(--text-tertiary);
    }

    @media (width < 720px) {
      height: 44px;
      font-size: calc(14px * var(--text-scale));
    }
  }

  .text {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;

    &.isCode {
      font: 400 calc(12.5px * var(--text-scale)) var(--mono);
      letter-spacing: 0;

      @media (width < 720px) {
        font-size: calc(13.5px * var(--text-scale));
      }
    }
  }

  .outcome {
    flex: none;
    max-width: 60%;
    margin-left: 6px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: calc(12px * var(--text-scale));
    color: var(--text-tertiary);

    @media (width < 720px) {
      font-size: calc(13px * var(--text-scale));
    }
  }

  @keyframes land {
    from {
      opacity: 0;
      transform: translateY(4px);
    }
  }
</style>
