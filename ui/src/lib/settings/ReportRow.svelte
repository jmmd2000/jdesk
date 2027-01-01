<script lang="ts">
  import AskFrame from "$lib/components/AskFrame.svelte";
  import Button from "$lib/components/Button.svelte";
  import CopyButton from "$lib/components/CopyButton.svelte";
  import ReadBox from "$lib/components/ReadBox.svelte";
  import { describeProblem } from "$lib/data/problems";
  import { helper } from "$lib/helper.svelte";
  import SettingRow from "./SettingRow.svelte";

  /** Makes a text about this jdesk with its logs, and saves it once it was shown. */
  let text = $state<string | null>(null);
  let isReading = $state(false);
  let problem = $state<string | null>(null);

  async function read(): Promise<void> {
    isReading = true;
    problem = null;
    try {
      text = await helper.actions.readReport();
    } catch (error) {
      problem = `${describeProblem(error)}.`;
    } finally {
      isReading = false;
    }
  }

  function save(report: string): void {
    const link = document.createElement("a");
    link.href = URL.createObjectURL(new Blob([report], { type: "text/plain" }));
    link.download = `jdesk-report-${new Date().toISOString().slice(0, 10)}.txt`;
    link.click();
    URL.revokeObjectURL(link.href);
    text = null;
  }
</script>

<SettingRow label="Report" note="Versions, settings and logs">
  <Button disabled={isReading} onclick={read}>{isReading ? "Reading" : "Show"}</Button>
</SettingRow>
{#if problem}<p role="alert">{problem}</p>{/if}

{#if text !== null}
  {@const report = text}
  <dialog aria-label="Report" onclose={() => (text = null)} {@attach dialog => dialog.showModal()}>
    <AskFrame label="Report" isPlain>
      {#snippet header()}<h3>Report</h3>{/snippet}
      <ReadBox content={report}><pre>{report}</pre></ReadBox>
      {#snippet footer()}
        <Button onclick={() => (text = null)}>Close</Button>
        <CopyButton text={report} variant="plain" isSmall={false} />
        <Button variant="primary" onclick={() => save(report)}>Save</Button>
      {/snippet}
    </AskFrame>
  </dialog>
{/if}

<style>
  dialog {
    width: min(720px, 100vw - 32px);
    margin: auto;
    padding: 0;
    border: 0;
    border-radius: var(--radius-large);
    background: none;
    box-shadow: var(--shadow-large);
    color: var(--text);

    /* The text is long, so it gets more of the screen than in a card. */
    & :global(.box) {
      max-height: 60dvh;
    }

    &::backdrop {
      background: oklch(0.2 0.01 270 / 0.3);
    }
  }

  pre {
    font: inherit;
    font-weight: 400;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }

  p {
    font-size: calc(13px * var(--text-scale));
    font-weight: 500;
  }
</style>
