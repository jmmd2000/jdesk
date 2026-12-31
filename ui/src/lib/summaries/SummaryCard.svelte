<script lang="ts">
  import { agentNames } from "$lib/chats/labels";
  import { formatWhen } from "$lib/chats/times";
  import { clock } from "$lib/clock.svelte";
  import Icon from "$lib/components/Icon.svelte";
  import type { SummaryRow } from "$lib/messages/rows";
  import SummaryText from "./SummaryText.svelte";

  /** The summary that goes out with the first message of a new chat. */
  let { summary, projectName, remove }: { summary: SummaryRow; projectName: string; remove: () => void } = $props();

  const title = $derived(`Latest summary in ${projectName}`);
</script>

<section aria-label={title}>
  <header>
    <Icon name="file" />
    <h2>{title}</h2>
    <span class="origin">{agentNames[summary.agent]} · {formatWhen(summary.written_at, clock.minute)}</span>
    <button type="button" aria-label="Remove the summary" onclick={remove}><Icon name="close" /></button>
  </header>
  <div><SummaryText raw={summary.raw} /></div>
</section>

<style>
  section {
    margin-bottom: 12px;
    padding: 12px 14px;
    border: 1px solid var(--border);
    border-radius: var(--radius-large);
    background: var(--background);
  }

  header {
    margin-bottom: 8px;
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 12px;
    color: var(--text-tertiary);

    & > :global(svg) {
      flex: none;
    }

    @media (width < 720px) {
      flex-wrap: wrap;
      margin-bottom: 0;
      font-size: 13px;
    }
  }

  h2,
  .origin {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  h2 {
    @media (width < 720px) {
      flex: 1 1 0;
    }

    font-size: inherit;
    font-weight: 500;
    color: var(--text-secondary);
  }

  .origin {
    flex: 0 100 auto;

    @media (width < 720px) {
      order: 1;
      flex: 1 0 100%;
      margin: -8px 0 4px 24px;
    }
  }

  button {
    flex: none;
    width: 24px;
    height: 24px;
    margin: -4px -4px -4px auto;
    border-radius: var(--radius-tiny);
    display: grid;
    place-items: center;

    &:hover {
      background: var(--fill);
      color: var(--text);
    }

    @media (width < 720px) {
      width: 44px;
      height: 44px;
      margin: -8px -12px 0 auto;
    }
  }

  div {
    max-height: 40dvh;
    overflow: hidden auto;
  }
</style>
