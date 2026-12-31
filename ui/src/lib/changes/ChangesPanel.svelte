<script lang="ts">
  import Button from "$lib/components/Button.svelte";
  import { goto } from "$app/navigation";
  import { helper } from "$lib/helper.svelte";
  import Panel from "$lib/shell/Panel.svelte";
  import { openChat } from "$lib/shell/openChat.svelte";
  import FilePath from "./FilePath.svelte";
  import LineCounts from "./LineCounts.svelte";
  import { changesAddress } from "./chatAddresses";
  import { groupByFile } from "./fileChanges";

  const chat = $derived(openChat.row);
  const chatID = $derived(chat?.id);
  const status = $derived(chatID === undefined ? undefined : helper.rows.findPartStatus("changes", chatID));
  const files = $derived(chatID !== undefined && status === "ready" ? groupByFile(helper.rows.changingCalls(chatID), helper.rows.chatRows(chatID)) : []);

  $effect(() => {
    if (chatID !== undefined) helper.openChanges(chatID);
  });
</script>

<Panel panel="changes" note={files.length > 0 ? files.length : undefined}>
  {#snippet controls()}
    <!-- eslint-disable-next-line svelte/no-navigation-without-resolve -- changesAddress resolves it -->
    {#if chat && files.length > 0}<span><Button isSmall onclick={() => goto(changesAddress(chat.id))}>Review</Button></span>{/if}
  {/snippet}

  {#if !chat}
    <p>No open chat</p>
  {:else if status === "failed"}
    <p>The changes didn't load</p>
    <div class="retry"><Button onclick={() => helper.openChanges(chat.id)}>Retry</Button></div>
  {:else if status === "ready"}
    <ul>
      {#each files as file (file.path)}
        <li>
          <!-- eslint-disable-next-line svelte/no-navigation-without-resolve -- changesAddress resolves it -->
          <a href={changesAddress(chat.id, file.path)}><FilePath path={file.path} folder={chat.folder} /><LineCounts added={file.added} removed={file.removed} /></a>
        </li>
      {:else}
        <li class="none">No changes</li>
      {/each}
    </ul>
  {/if}
</Panel>

<style>
  span {
    margin-left: auto;
    padding-right: 4px;
  }

  a {
    height: 28px;
    padding: 0 8px;
    border-radius: var(--radius-small);
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto auto;
    gap: 8px;
    align-items: center;
    text-decoration: none;
    transition: background-color 120ms var(--ease);

    &:hover {
      background: var(--fill);
    }

    @media (width < 720px) {
      height: 44px;
    }
  }

  p,
  .none {
    padding: 4px 8px;
    font-size: 13px;
    color: var(--text-tertiary);
  }

  .retry {
    padding: 4px 8px;
  }
</style>
