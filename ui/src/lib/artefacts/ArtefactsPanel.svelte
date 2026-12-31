<script lang="ts">
  import { showUnseen } from "$lib/chats/approvals";
  import { formatWhen } from "$lib/chats/times";
  import { clock } from "$lib/clock.svelte";
  import Button from "$lib/components/Button.svelte";
  import { helper } from "$lib/helper.svelte";
  import Panel from "$lib/shell/Panel.svelte";
  import { openChat } from "$lib/shell/openChat.svelte";
  import ArtefactLink from "./ArtefactLink.svelte";
  import { artefactMotion } from "./artefactMotion.svelte";
  import ArtefactThumb from "./ArtefactThumb.svelte";
  import { kindNames, newestVersion } from "./display";
  import { openArtefact } from "./openArtefact.svelte";

  const chatID = $derived(openChat.row?.id);
  const status = $derived(chatID === undefined ? undefined : helper.rows.findPartStatus("artefacts", chatID));
  const artefacts = $derived(chatID !== undefined && status === "ready" ? helper.rows.chatArtefacts(chatID) : []);
  const openID = $derived(openArtefact.artefact?.row.id);
</script>

<Panel panel="artefacts" note={artefacts.length > 0 ? artefacts.length : undefined}>
  {#if chatID !== undefined && status === "failed"}
    <p>The artefacts didn't load</p>
    <div class="retry"><Button onclick={() => helper.openArtefacts(chatID)}>Retry</Button></div>
  {:else if status === "ready"}
    <ul>
      {#each artefacts as artefact (artefact.row.id)}
        {@const version = newestVersion(artefact)}
        <li>
          <ArtefactLink artefact={artefact.row} picture="panel" isCurrent={artefact.row.id === openID}>
            <span class={["row", { isOpen: artefact.row.id === openID }]}>
              <span class="picture" style:view-transition-name={artefactMotion.pictureName(artefact.row.id, "panel")}><ArtefactThumb artefact={artefact.row} {version} /></span>
              <span class="words">
                <b title={showUnseen(artefact.row.path)}>{showUnseen(artefact.row.path)}</b>
                <small>{kindNames[artefact.row.kind]} · Version {version.position} · {formatWhen(version.seen_at, clock.minute)}</small>
              </span>
            </span>
          </ArtefactLink>
        </li>
      {/each}
    </ul>
  {/if}
</Panel>

<style>
  .row {
    padding: 6px 8px;
    border-radius: var(--radius-small);
    display: grid;
    grid-template-columns: 72px minmax(0, 1fr);
    gap: 12px;
    align-items: center;
    transition: background-color 120ms var(--ease);

    &:hover,
    &.isOpen {
      background: var(--fill);
    }
  }

  .picture {
    height: 48px;
    display: grid;
  }

  .words {
    display: grid;
    gap: 2px;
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

    @media (width < 720px) {
      font-size: calc(13.5px * var(--text-scale));
    }
  }

  small {
    font-size: calc(12px * var(--text-scale));
    font-variant-numeric: tabular-nums;
    color: var(--text-tertiary);

    @media (width < 720px) {
      font-size: calc(13px * var(--text-scale));
    }
  }

  p {
    padding: 4px 8px;
    font-size: calc(13px * var(--text-scale));
    color: var(--text-tertiary);
  }

  .retry {
    padding: 4px 8px;
  }
</style>
