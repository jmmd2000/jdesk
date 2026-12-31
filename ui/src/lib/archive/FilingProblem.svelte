<script lang="ts">
  import StatusLine from "$lib/components/StatusLine.svelte";
  import { chatFiling } from "./chatFiling.svelte";

  /** Says that a chat was not archived or not brought back. With no chat named it does so for any. */
  let { chatID }: { chatID?: string } = $props();

  const problem = $derived(chatFiling.problem);
</script>

{#if problem && (chatID === undefined || problem.chatID === chatID)}<StatusLine title={problem.title}>{problem.detail}</StatusLine>{/if}
