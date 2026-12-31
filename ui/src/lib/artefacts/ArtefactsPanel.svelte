<script lang="ts">
  import { showUnseen } from "$lib/chats/approvals";
  import { formatWhen } from "$lib/chats/times";
  import { clock } from "$lib/clock.svelte";
  import Button from "$lib/components/Button.svelte";
  import { helper } from "$lib/helper.svelte";
  import { screen } from "$lib/screen.svelte";
  import Panel from "$lib/shell/Panel.svelte";
  import { openChat } from "$lib/shell/openChat.svelte";
  import ArtefactLink from "./ArtefactLink.svelte";
  import ArtefactPane from "./ArtefactPane.svelte";
  import ArtefactThumb from "./ArtefactThumb.svelte";
  import { kindNames, newestVersion } from "./display";
  import { openArtefact } from "./openArtefact.svelte";

  const chatID = $derived(openChat.row?.id);
  const status = $derived(chatID === undefined ? undefined : helper.rows.findPartStatus("artefacts", chatID));
  const artefacts = $derived(chatID !== undefined && status === "ready" ? helper.rows.chatArtefacts(chatID) : []);
  /** A phone shows an open artefact on a screen of its own. */
  const shown = $derived(screen.isPhone ? undefined : openArtefact.artefact);

  $effect(() => {
    if (chatID !== undefined) helper.openArtefacts(chatID);
  });
</script>

<Panel panel="artefacts" note={artefacts.length > 0 ? artefacts.length : undefined} isWide={shown !== undefined}>
  {#if chatID === undefined}
    <p>No open chat</p>
  {:else if status === "failed"}
    <p>The artefacts didn't load</p>
    <div class="retry"><Button onclick={() => helper.openArtefacts(chatID)}>Retry</Button></div>
  {:else if shown}
    {#key shown.row.id}<div class="pane"><ArtefactPane artefact={shown} position={openArtefact.position} /></div>{/key}
  {:else if status === "ready"}
    <ul>
      {#each artefacts as artefact (artefact.row.id)}
        {@const version = newestVersion(artefact)}
        <li>
          <ArtefactLink artefact={artefact.row}>
            <span class="row">
              <span class="picture"><ArtefactThumb artefact={artefact.row} {version} /></span>
              <span class="words">
                <b title={showUnseen(artefact.row.path)}>{showUnseen(artefact.row.path)}</b>
                <small>{kindNames[artefact.row.kind]} · Version {version.position} · {formatWhen(version.seen_at, clock.minute)}</small>
              </span>
            </span>
          </ArtefactLink>
        </li>
      {:else}
        <li class="none">No artefacts</li>
      {/each}
    </ul>
  {/if}
</Panel>

<style>
  .pane {
    height: 100%;
    padding: 0 8px;
    display: flex;
  }

  .row {
    padding: 6px 8px;
    border-radius: var(--radius-small);
    display: grid;
    grid-template-columns: 72px minmax(0, 1fr);
    gap: 12px;
    align-items: center;
    transition: background-color 120ms var(--ease);

    &:hover {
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
    font: 500 12.5px/1.5 var(--mono);
    letter-spacing: 0;

    @media (width < 720px) {
      font-size: 13.5px;
    }
  }

  small {
    font-size: 12px;
    font-variant-numeric: tabular-nums;
    color: var(--text-tertiary);

    @media (width < 720px) {
      font-size: 13px;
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
