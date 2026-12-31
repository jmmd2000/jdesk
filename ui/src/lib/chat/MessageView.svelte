<script lang="ts">
  import type { MessageItem } from "$lib/chats/messageItems";
  import { thinking } from "$lib/preferences.svelte";
  import Fold from "./Fold.svelte";
  import Markdown from "./Markdown.svelte";
  import Prompt from "./Prompt.svelte";

  /** `handoverLabel` names the text that was sent in front of the first message. `isWanted` is set when a link led to this one. */
  let { item, handoverLabel = "Handover", isWanted = false }: { item: MessageItem; handoverLabel?: string; isWanted?: boolean } = $props();
</script>

{#if item.type === "prompt"}
  <Prompt text={item.text} attachments={item.attachments} {isWanted} />
{:else if item.type === "handover"}
  <Fold label={handoverLabel} texts={[item.text]} />
{:else if item.type === "reply"}
  <Markdown text={item.text} />
{:else}
  <Fold label="Thinking" texts={item.thoughts} startsOpen={thinking.current === "open"} />
{/if}
