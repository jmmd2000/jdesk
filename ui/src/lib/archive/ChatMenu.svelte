<script lang="ts">
  import Icon from "$lib/components/Icon.svelte";
  import type { MenuItem } from "$lib/components/Menu.svelte";
  import Picker from "$lib/components/Picker.svelte";
  import type { ChatRow } from "$lib/messages/rows";
  import { chatFiling } from "./chatFiling.svelte";

  /** What can be done with a whole chat. One that works or waits for an answer has to end its turn first. */
  let { chat }: { chat: ChatRow } = $props();

  const isBusy = $derived(chat.state !== "idle");
  const isArchived = $derived(chat.archived_at !== null);
  const items: MenuItem[] = $derived([
    { type: "action", label: isArchived ? "Restore" : "Archive", icon: isArchived ? "restore" : "archive", isDisabled: isBusy, run: () => void chatFiling.setArchived(chat.id, !isArchived) },
    { type: "action", label: "Delete", icon: "trash", isDisabled: isBusy, run: () => chatFiling.askToDelete(chat) },
  ]);
</script>

<Picker label="Chat menu" menuLabel="Chat" {items} size="icon" isAtEnd><Icon name="more" /></Picker>
