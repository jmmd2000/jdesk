<script lang="ts">
  import { showUnseen } from "$lib/chats/approvals";
  import { chatTitle } from "$lib/chats/labels";
  import { formatWhen } from "$lib/chats/times";
  import { clock } from "$lib/clock.svelte";
  import Button from "$lib/components/Button.svelte";
  import Notice from "$lib/components/Notice.svelte";
  import { helper } from "$lib/helper.svelte";
  import EmptyMain from "$lib/shell/EmptyMain.svelte";
  import TopBar from "$lib/shell/TopBar.svelte";
  import ArtefactLink from "./ArtefactLink.svelte";
  import { artefactMotion } from "./artefactMotion.svelte";
  import ArtefactThumb from "./ArtefactThumb.svelte";
  import { kindNames, newestVersion } from "./display";
  import { groupByProject } from "./gallery";

  /** The artefacts of every chat, by project. */
  const status = $derived(helper.rows.galleryStatus);
  const groups = $derived(status === "ready" ? groupByProject(helper.rows.listArtefacts(), helper.rows.listChats(), helper.rows.listProjects()) : []);

  $effect(() => helper.openGallery());
</script>

<TopBar title="Artefacts" />
<EmptyMain>
  {#if status === "failed"}
    <div class="board">
      <Notice title="The artefacts didn't load">
        {#snippet footer()}<Button onclick={() => helper.openGallery()}>Retry</Button>{/snippet}
      </Notice>
    </div>
  {:else if status === "ready"}
    <div class="board">
      {#each groups as group (group.key)}
        <section aria-label={group.name}>
          <h2>{group.name} <span class="count">{group.items.length}</span></h2>
          <ul>
            {#each group.items as { artefact, chat } (artefact.row.id)}
              {@const version = newestVersion(artefact)}
              <li>
                <ArtefactLink artefact={artefact.row} picture="gallery">
                  <span class="tile">
                    <span class="picture" style:view-transition-name={artefactMotion.pictureName(artefact.row.id, "gallery")}><ArtefactThumb artefact={artefact.row} {version} /></span>
                    <b title={showUnseen(artefact.row.path)}>{showUnseen(artefact.row.path)}</b>
                    <small>{kindNames[artefact.row.kind]} · Version {version.position} · {formatWhen(version.seen_at, clock.minute)}</small>
                    <small>{chatTitle(chat)}</small>
                  </span>
                </ArtefactLink>
              </li>
            {/each}
          </ul>
        </section>
      {:else}
        <p>No artefacts yet</p>
      {/each}
    </div>
  {/if}
</EmptyMain>

<style>
  .board {
    padding: 24px;
    /* The clouds show under the board and not behind its text. */
    background: var(--background);

    @media (width < 720px) {
      padding: 16px;
    }
  }

  section + section {
    margin-top: 28px;
  }

  h2 {
    height: 20px;
    margin-bottom: 10px;
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: calc(13px * var(--text-scale));
    font-weight: 600;

    @media (width < 720px) {
      font-size: calc(14px * var(--text-scale));
    }
  }

  .count {
    font-size: calc(12px * var(--text-scale));
    font-weight: 500;
    font-variant-numeric: tabular-nums;
    color: var(--text-tertiary);
  }

  ul {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(160px, 1fr));
    gap: 20px 16px;
  }

  li {
    min-width: 0;
  }

  .tile {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 2px;
  }

  .picture {
    height: 112px;
    margin-bottom: 6px;
    display: grid;
  }

  .tile:hover .picture > :global(.thumb) {
    border-color: var(--text-tertiary);
  }

  b,
  small {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  b {
    font: 500 calc(12.5px * var(--text-scale))/1.5 var(--mono);
    letter-spacing: 0;
  }

  small {
    font-size: calc(12px * var(--text-scale));
    font-variant-numeric: tabular-nums;
    color: var(--text-tertiary);
  }

  p {
    color: var(--text-tertiary);
  }
</style>
