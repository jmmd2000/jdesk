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
    height: 34px;
    padding: 0 10px;
    border: 1px solid var(--border);
    border-radius: var(--radius-medium);
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 13px;
    animation: land 220ms var(--ease);

    & > :global(svg) {
      color: var(--text-tertiary);
    }

    @media (width < 720px) {
      height: 44px;
      padding: 0 12px;
      font-size: 14px;
    }
  }

  .text {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;

    &.isCode {
      font: 400 12.5px var(--mono);
      letter-spacing: 0;

      @media (width < 720px) {
        font-size: 13.5px;
      }
    }
  }

  .outcome {
    flex: none;
    max-width: 60%;
    margin-left: auto;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 12px;
    color: var(--text-tertiary);

    @media (width < 720px) {
      font-size: 13px;
    }
  }

  @keyframes land {
    from {
      opacity: 0;
      transform: translateY(4px);
    }
  }
</style>
