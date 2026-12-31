<script lang="ts">
  import ArtefactLink from "$lib/artefacts/ArtefactLink.svelte";
  import ArtefactThumb from "$lib/artefacts/ArtefactThumb.svelte";
  import { newestVersion } from "$lib/artefacts/display";
  import { entryAddress } from "$lib/changes/chatAddresses";
  import { chatPlace, chatTitle } from "$lib/chats/labels";
  import { formatWhen } from "$lib/chats/times";
  import { clock } from "$lib/clock.svelte";
  import AgentMark from "$lib/components/AgentMark.svelte";
  import AgentStack from "$lib/components/AgentStack.svelte";
  import { helper } from "$lib/helper.svelte";
  import MatchedText from "./MatchedText.svelte";
  import { matchPieces } from "./matchPieces";
  import { messageAddress } from "./messageAddress";
  import type { ResultRow } from "./search.svelte";

  let { row, wantedText, isChosen }: { row: ResultRow; wantedText: string; isChosen: boolean } = $props();

  const option = $derived({ id: row.id, role: "option", "aria-selected": isChosen } as const);
</script>

{#snippet time(at: number)}
  <time datetime={new Date(at).toISOString()}>{formatWhen(at, clock.minute)}</time>
{/snippet}

<!-- eslint-disable svelte/no-navigation-without-resolve -- entryAddress and messageAddress resolve theirs -->
{#if row.kind === "chats"}
  <a {...option} href={entryAddress(row.entry)}>
    <span class={["row", { isChosen }]}>
      <AgentStack agents={row.entry.agents} />
      <b><MatchedText pieces={matchPieces(row.entry.title, wantedText)} /></b>
      <small class="place">{chatPlace(row.entry, helper.rows.findProject(row.entry.projectID))}</small>
      {@render time(row.entry.lastActivityAt)}
    </span>
  </a>
{:else if row.kind === "artefacts"}
  {@const version = newestVersion(row.artefact)}
  <ArtefactLink {...option} artefact={row.artefact.row}>
    <span class={["row", { isChosen }]}>
      <span class="picture"><ArtefactThumb artefact={row.artefact.row} {version} /></span>
      <b><MatchedText pieces={matchPieces(row.artefact.row.path, wantedText)} /></b>
      <small class="place">{chatTitle(row.chat)}</small>
      {@render time(version.seen_at)}
    </span>
  </ArtefactLink>
{:else}
  {@const { count, hit } = row.result}
  <a {...option} href={messageAddress(row.chat.id, hit)}>
    <span class={["row message", { isChosen }]}>
      <span class="mark"><AgentMark agent={hit.agent} /></span>
      <b>{chatTitle(row.chat)}</b>
      <small>{[row.chat.archived_at !== null && "Archived", count > 1 && `${count.toLocaleString("en-IE")} matches`].filter(detail => detail !== false).join(" · ")}</small>
      {@render time(hit.at)}
      <span class="snippet"><MatchedText pieces={hit.snippet} /></span>
    </span>
  </a>
{/if}

<!-- eslint-enable svelte/no-navigation-without-resolve -->

<style>
  a {
    display: block;
    text-decoration: none;
  }

  .row {
    min-height: calc(38px * var(--text-scale) - var(--row-tightening));
    padding: 0 12px;
    border-radius: var(--radius-small);
    display: flex;
    align-items: center;
    gap: 10px;

    &:hover,
    &.isChosen {
      background: var(--fill);
    }

    &:has(.picture) {
      min-height: 44px;
    }

    @media (width < 720px) {
      min-height: calc(48px * var(--text-scale) - var(--row-tightening));
    }
  }

  b,
  small {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  b {
    font-weight: 500;
  }

  small,
  time {
    font-size: calc(13px * var(--text-scale));
    color: var(--text-tertiary);
  }

  /* The title is cut last. */
  small {
    flex: 0 10 auto;
    margin-left: auto;
  }

  time {
    flex: none;
    min-width: 52px;
    font-variant-numeric: tabular-nums;
    text-align: right;
  }

  .place {
    @container (width < 700px) {
      display: none;
    }
  }

  .place + time {
    @container (width < 700px) {
      margin-left: auto;
    }
  }

  .picture {
    flex: none;
    width: 44px;
    height: 28px;
    display: grid;
  }

  .message {
    padding-block: 9px;
    display: grid;
    grid-template-columns: 14px minmax(0, 1fr) auto auto;
    align-items: baseline;
    row-gap: 0;
  }

  .mark {
    align-self: center;
  }

  .snippet {
    grid-column: 2 / -1;
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    overflow: hidden;
    overflow-wrap: anywhere;
    color: var(--text-secondary);
  }
</style>
