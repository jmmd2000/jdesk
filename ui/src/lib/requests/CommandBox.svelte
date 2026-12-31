<script lang="ts">
  import ReadBox from "$lib/components/ReadBox.svelte";

  /** `isRead` turns true once both the start and the end of the text have been in view. */
  let { text, isShort, isRead = $bindable(false) }: { text: string; isShort: boolean; isRead?: boolean } = $props();
</script>

<ReadBox content={text} {isShort} bind:isRead><pre>{text}</pre></ReadBox>

<style>
  pre {
    font: inherit;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
</style>
