<script lang="ts">
  import { page } from "$app/state";
  import { formatClockTime } from "$lib/chats/times";
  import AgentMark from "$lib/components/AgentMark.svelte";
  import Button from "$lib/components/Button.svelte";
  import Notice from "$lib/components/Notice.svelte";
  import { helper } from "$lib/helper.svelte";
  import type { ChatRow } from "$lib/messages/rows";
  import { screen } from "$lib/screen.svelte";
  import FileDiff from "./FileDiff.svelte";
  import FilePath from "./FilePath.svelte";
  import LineCounts from "./LineCounts.svelte";
  import { changesAddress } from "./chatAddresses";
  import { callName, groupByFile } from "./fileChanges";

  /** Every file a chat changed, and the changes to the one that is open. A phone shows the list or the file. */
  let { chat }: { chat: ChatRow } = $props();

  const status = $derived(helper.rows.findPartStatus("changes", chat.id));
  const files = $derived(status === "ready" ? groupByFile(helper.rows.changingCalls(chat.id), helper.rows.chatRows(chat.id)) : []);
  const wantedPath = $derived(page.url.searchParams.get("file"));
  const openFile = $derived(files.find(file => file.path === wantedPath) ?? (screen.isPhone ? undefined : files[0]));
  const total = $derived(files.reduce((sum, file) => ({ added: sum.added + file.added, removed: sum.removed + file.removed }), { added: 0, removed: 0 }));

  $effect(() => helper.openChanges(chat.id));
</script>

{#if status === "failed"}
  <div class="notice">
    <Notice title="The changes didn't load">
      {#snippet footer()}<Button onclick={() => helper.openChanges(chat.id)}>Retry</Button>{/snippet}
    </Notice>
  </div>
{:else if status === "ready" && files.length === 0}
  <p>No changes</p>
{:else if status === "ready"}
  <div class="container">
    <div class="review">
      {#if !screen.isPhone || !openFile}
        <nav aria-label="Files">
          <h2>Files <span class="count">{files.length}</span><span class="end"><LineCounts added={total.added} removed={total.removed} /></span></h2>
          <ul>
            {#each files as file (file.path)}
              <li>
                <!-- eslint-disable-next-line svelte/no-navigation-without-resolve -- changesAddress resolves it -->
                <a href={changesAddress(chat.id, file.path)} aria-current={file === openFile ? "true" : undefined}>
                  <FilePath path={file.path} folder={chat.folder} /><LineCounts added={file.added} removed={file.removed} />
                </a>
                <ul>
                  {#each file.edits as edit (edit.key)}
                    <li class="edit">
                      <span
                        >{#if edit.agent}<AgentMark agent={edit.agent} />{/if}</span
                      >
                      <span class="name">{callName(edit)}</span>
                      <time datetime={new Date(edit.toolCall.started_at).toISOString()}>{formatClockTime(edit.toolCall.started_at)}</time>
                      <LineCounts added={edit.added} removed={edit.removed} />
                    </li>
                  {/each}
                </ul>
              </li>
            {/each}
          </ul>
        </nav>
      {/if}
      {#if openFile}
        {#key openFile.path}
          <div class="file">
            <h2><FilePath path={openFile.path} folder={chat.folder} /></h2>
            {#each openFile.edits as edit (edit.key)}<FileDiff {edit} />{/each}
          </div>
        {/key}
      {/if}
    </div>
  </div>
{/if}

<style>
  /* The docks decide how wide the view is, so its parts follow its own width. */
  .container {
    flex: 1;
    min-height: 0;
    display: grid;
    container: review / inline-size;
  }

  .review {
    min-height: 0;
    display: grid;
    grid-template-columns: 352px minmax(0, 1fr);

    @container review (width < 960px) {
      grid-template-columns: 272px minmax(0, 1fr);
    }

    @container review (width < 640px) {
      grid-template: auto minmax(0, 1fr) / minmax(0, 1fr);
    }
  }

  nav {
    padding: 24px 16px;
    border-right: 1px solid var(--border);
    overflow: hidden auto;

    @container review (width < 640px) {
      max-height: 240px;
      border-right: 0;
      border-bottom: 1px solid var(--border);
    }

    @media (width < 720px) {
      max-height: none;
      padding: 12px 8px;
      border: 0;
    }
  }

  h2 {
    min-height: 20px;
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: calc(13px * var(--text-scale));
    font-weight: 600;
  }

  nav h2 {
    margin-bottom: 10px;
    padding: 0 8px;
  }

  .count {
    font-weight: 400;
    color: var(--text-tertiary);
  }

  .end {
    margin-left: auto;
    display: flex;
    gap: 8px;
  }

  nav > ul > li + li {
    margin-top: 8px;
  }

  a {
    height: calc(32px * var(--text-scale) - var(--row-tightening));
    padding: 0 8px;
    border-radius: var(--radius-small);
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto auto;
    gap: 8px;
    align-items: center;
    text-decoration: none;
    transition: background-color 120ms var(--ease);

    &:hover,
    &[aria-current="true"] {
      background: var(--fill);
    }

    &[aria-current="true"] {
      font-weight: 500;
    }

    @media (width < 720px) {
      height: 44px;
    }
  }

  .edit {
    height: calc(28px * var(--text-scale) - var(--row-tightening));
    padding: 0 8px;
    display: grid;
    grid-template-columns: 10px minmax(0, 1fr) auto auto auto;
    gap: 8px;
    align-items: center;
    font-size: calc(13px * var(--text-scale));
    color: var(--text-secondary);
  }

  .name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  time {
    font-size: calc(12px * var(--text-scale));
    font-variant-numeric: tabular-nums;
    color: var(--text-tertiary);
  }

  .file {
    min-width: 0;
    padding: 24px;
    display: flex;
    flex-direction: column;
    gap: 12px;
    overflow: hidden auto;

    & > :global(*) {
      flex: none;
    }

    @media (width < 720px) {
      padding: 16px;
    }
  }

  p,
  .notice {
    padding: 24px;
    color: var(--text-secondary);

    @media (width < 720px) {
      padding: 16px;
    }
  }
</style>
