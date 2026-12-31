<script lang="ts">
  import Button from "$lib/components/Button.svelte";
  import ClosedBox from "$lib/components/ClosedBox.svelte";
  import type { ChatRow } from "$lib/messages/rows";
  import { chatFiling } from "./chatFiling.svelte";

  /** The foot of an archived chat, which takes no messages until it is brought back. */
  let { chat }: { chat: ChatRow } = $props();
</script>

<ClosedBox title="Archived." problem={null}>
  {#snippet action()}<Button onclick={() => chatFiling.setArchived(chat.id, false)}>Restore</Button>{/snippet}
</ClosedBox>
