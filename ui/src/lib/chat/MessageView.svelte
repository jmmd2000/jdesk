<script lang="ts">
  import type { MessageItem } from "$lib/chats/messageItems";
  import Fold from "./Fold.svelte";
  import Markdown from "./Markdown.svelte";
  import Prompt from "./Prompt.svelte";

  /** `handoverLabel` names the text that was sent in front of the first message. */
  let { item, handoverLabel = "Handover" }: { item: MessageItem; handoverLabel?: string } = $props();
</script>

{#if item.type === "prompt"}
  <Prompt text={item.text} attachments={item.attachments} />
{:else if item.type === "handover"}
  <Fold label={handoverLabel} texts={[item.text]} />
{:else if item.type === "reply"}
  <Markdown text={item.text} />
  {#if item.thoughts.length > 0}<Fold label="Thinking" texts={item.thoughts} />{/if}
{:else}
  <Fold label="Thinking" texts={item.thoughts} />
{/if}
