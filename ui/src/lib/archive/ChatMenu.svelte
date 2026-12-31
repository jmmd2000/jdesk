<script lang="ts">
  import Icon from "$lib/components/Icon.svelte";
  import Picker from "$lib/components/Picker.svelte";
  import type { ChatRow } from "$lib/messages/rows";
  import { chatMenuItems } from "./chatMenuItems";

  let { chat }: { chat: ChatRow } = $props();
</script>

<Picker label="Chat menu" menuLabel="Chat" items={chatMenuItems(chat)} size="icon" isAtEnd><Icon name="more" /></Picker>
