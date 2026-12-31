<script lang="ts">
  import DrawnBlock from "./DrawnBlock.svelte";
  import Markdown from "./Markdown.svelte";

  /** Markdown that a reply has in a code block, such as a draft of a file. */
  let { source }: { source: string } = $props();
</script>

<DrawnBlock {source} name="Document"><Markdown text={source} isDocument /></DrawnBlock>
