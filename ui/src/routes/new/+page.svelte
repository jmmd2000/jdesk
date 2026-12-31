<script lang="ts">
  import { findProjectAt, newestChat } from "$lib/chats/folders";
  import { shortenPath } from "$lib/chats/labels";
  import { helper } from "$lib/helper.svelte";
  import NewChat from "$lib/newChat/NewChat.svelte";
  import EmptyMain from "$lib/shell/EmptyMain.svelte";
  import TopBar from "$lib/shell/TopBar.svelte";

  let pickedFolder = $state<string | null>(null);
  const folder = $derived(pickedFolder ?? newestChat(helper.rows.listChats())?.folder ?? "");
  const project = $derived(findProjectAt(helper.rows.listProjects(), folder));
</script>

<TopBar title="New chat" place={project?.name ?? shortenPath(folder)} />
<EmptyMain><NewChat {folder} {project} chooseFolder={picked => (pickedFolder = picked)} /></EmptyMain>
