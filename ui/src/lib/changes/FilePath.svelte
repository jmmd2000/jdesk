<script lang="ts">
  import { showUnseen } from "$lib/chats/approvals";
  import { pathInFolder } from "./fileChanges";

  /** A path in one line. When it is too long, the folders are cut and the file's name stays. */
  let { path, folder }: { path: string; folder: string } = $props();

  const shown = $derived(showUnseen(pathInFolder(path, folder)));
  const nameStart = $derived(shown.lastIndexOf("/") + 1);
</script>

<span class="path" title={shown}><span class="folders">{shown.slice(0, nameStart)}</span><span class="name">{shown.slice(nameStart)}</span></span>

<style>
  span {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .path {
    display: flex;
    font-family: var(--mono);
    font-size: calc(12.5px * var(--text-scale));
    letter-spacing: 0;

    @media (width < 720px) {
      font-size: calc(13.5px * var(--text-scale));
    }
  }

  .folders {
    flex: 0 1000 auto;
  }

  .name {
    flex: 0 1 auto;
  }
</style>
