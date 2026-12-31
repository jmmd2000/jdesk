<script lang="ts">
  import Button from "$lib/components/Button.svelte";
  import { describeProblem } from "$lib/data/problems";
  import { helper } from "$lib/helper.svelte";
  import type { Answers, ArtefactRow, ArtefactVersionRow } from "$lib/messages/rows";
  import { panelDrag } from "$lib/shell/panelDrag.svelte";
  import { panelLayout } from "$lib/shell/panelLayout.svelte";
  import { readPageMessage } from "./answers";

  interface Props {
    artefact: ArtefactRow;
    version: ArtefactVersionRow;
    /** What the page gets back when it opens. */
    findAnswers: () => Answers | null;
    onanswers: (answers: Answers) => void;
  }

  /**
   * A page an agent made, in a frame. The page comes from the helper's second port and is never part of this one.
   * The address works once, so a change of version or of scripts needs a new frame.
   */
  let { artefact, version, findAnswers, onanswers }: Props = $props();

  let address = $state<string | null>(null);
  let problem = $state<string | null>(null);
  let frame = $state<HTMLIFrameElement>();

  async function load(): Promise<void> {
    problem = null;
    try {
      address = await helper.actions.openArtefact(artefact.id, version.position);
    } catch (error) {
      problem = `The artefact didn't load. ${describeProblem(error)}.`;
    }
  }

  /** Only the page itself is heard. A frame that it made has a window of its own. */
  function hear(event: MessageEvent): void {
    const page = frame?.contentWindow;
    if (!page || event.source !== page) return;
    const message = readPageMessage(event.data);
    if (message?.type === "answers") onanswers(message.answers);
    if (message?.type === "ready") giveAnswers(page);
  }

  function giveAnswers(page: Window): void {
    const answers = findAnswers();
    // The page has no origin that could be named here.
    if (answers) page.postMessage({ type: "answers", answers }, "*");
  }

  void load();
</script>

<svelte:window onmessage={hear} />

{#if problem}
  <p role="alert">{problem} <Button onclick={() => void load()}>Retry</Button></p>
{:else if address}
  <!-- Never add allow-same-origin: the page could then read what the browser keeps for the helper's second port. -->
  <iframe
    bind:this={frame}
    title={artefact.path}
    sandbox={artefact.scripts_allowed ? "allow-scripts" : ""}
    referrerpolicy="no-referrer"
    src={address}
    class={{ isPassedOver: panelDrag.lifted || panelLayout.isResizing }}
  ></iframe>
{/if}

<style>
  iframe {
    width: 100%;
    height: 100%;
    border: 0;
    display: block;

    /* The frame would take the pointer from a panel or an edge that is dragged over it. */
    &.isPassedOver {
      pointer-events: none;
    }
  }

  p {
    padding: 16px;
    font-size: calc(13px * var(--text-scale));
    color: var(--text-secondary);
  }
</style>
