<script lang="ts">
  import Markdown from "$lib/chat/Markdown.svelte";
  import { showUnseen } from "$lib/chats/approvals";
  import { readSummary } from "$lib/chats/summaries";

  /** A summary in its sections, or whole when it has none. A summary can go to another vendor, so characters that draw nothing are written out. */
  let { raw }: { raw: string } = $props();

  const text = $derived(showUnseen(raw.replaceAll("\r\n", "\n")));
  const sections = $derived(readSummary(text));
</script>

<div>
  {#if sections}
    <dl>
      {#each sections as section (section.title)}
        {#if section.text}
          <dt>{section.title}</dt>
          <dd><Markdown text={section.text} /></dd>
        {/if}
      {/each}
    </dl>
  {:else}
    <Markdown {text} />
  {/if}
</div>

<style>
  div {
    font-size: 13px;

    & :global(div) {
      line-height: 1.45;
    }

    @media (width < 720px) {
      font-size: 14px;
    }
  }

  dl,
  dd {
    margin: 0;
  }

  dt {
    margin-top: 8px;
    font-size: 12px;
    color: var(--text-tertiary);

    &:first-child {
      margin-top: 0;
    }

    @media (width < 720px) {
      font-size: 13px;
    }
  }
</style>
