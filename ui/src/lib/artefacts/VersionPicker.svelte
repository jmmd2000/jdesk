<script lang="ts">
  import { formatWhen } from "$lib/chats/times";
  import { clock } from "$lib/clock.svelte";
  import type { Artefact } from "$lib/data/rowStore";
  import type { ArtefactVersionRow } from "$lib/messages/rows";
  import ArtefactLink from "./ArtefactLink.svelte";
  import ArtefactThumb from "./ArtefactThumb.svelte";
  import { newestVersion } from "./display";

  let { artefact, shown }: { artefact: Artefact; shown: ArtefactVersionRow } = $props();

  let list: HTMLElement;

  // A long list opens at the version that is shown.
  $effect(() => {
    void shown.id;
    list.querySelector("[aria-current]")?.scrollIntoView({ block: "nearest", inline: "nearest" });
  });
</script>

<ol aria-label="Versions" bind:this={list}>
  {#each artefact.versions as version (version.id)}
    {@const isShown = version.id === shown.id}
    <li>
      <ArtefactLink artefact={artefact.row} position={version === newestVersion(artefact) ? undefined : version.position} isCurrent={isShown} replacesState>
        <span class={["version", { isShown }]}>
          <span class="picture"><ArtefactThumb artefact={artefact.row} {version} /></span>
          <span>{version.position} · {formatWhen(version.seen_at, clock.minute)}</span>
        </span>
      </ArtefactLink>
    </li>
  {/each}
</ol>

<style>
  ol {
    flex: none;
    /* Room for the ring of the version that is shown. */
    margin: -4px;
    padding: 4px;
    display: flex;
    gap: 8px;
    overflow: auto hidden;
  }

  li {
    flex: none;
    scroll-margin: 4px;
  }

  .version {
    width: 104px;
    padding: 6px;
    border: 1px solid var(--border);
    border-radius: var(--radius-medium);
    display: grid;
    gap: 6px;
    font-size: 12px;
    font-variant-numeric: tabular-nums;
    color: var(--text-tertiary);

    &:hover {
      border-color: var(--border-strong);
    }

    &.isShown {
      border-color: var(--accent);
      box-shadow: 0 0 0 3px var(--accent-ring);
      font-weight: 500;
      color: var(--text);
    }
  }

  .picture {
    height: 48px;
    display: grid;
  }
</style>
