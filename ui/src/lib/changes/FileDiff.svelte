<script lang="ts">
  import { showUnseen } from "$lib/chats/approvals";
  import { formatWhen, formatClockTime, isToday } from "$lib/chats/times";
  import { clock } from "$lib/clock.svelte";
  import AgentMark from "$lib/components/AgentMark.svelte";
  import Button from "$lib/components/Button.svelte";
  import { readContentText } from "$lib/data/content";
  import { describeProblem } from "$lib/data/problems";
  import LineCounts from "./LineCounts.svelte";
  import { callAddress } from "./chatAddresses";
  import { parseDiff, type DiffLine } from "./diff";
  import { callName, type FileEdit } from "./fileChanges";

  /** A diff can have many thousands of lines, and drawing them all at once would hold up the window. */
  const linesPerPage = 500;

  let { edit }: { edit: FileEdit } = $props();

  let lines = $state.raw<DiffLine[] | null>(null);
  let problem = $state<string | null>(null);
  let shownCount = $state(linesPerPage);

  const signs = { added: "+", removed: "−", same: "", gap: "" };
  const hiddenCount = $derived((lines?.length ?? 0) - shownCount);
  const startedAt = $derived(edit.toolCall.started_at);

  async function load(): Promise<void> {
    problem = null;
    try {
      lines = parseDiff(await readContentText(edit.diffHash));
    } catch (error) {
      problem = `The change didn't load. ${describeProblem(error)}.`;
    }
  }

  void load();
</script>

<section aria-label={callName(edit)}>
  <header>
    {#if edit.agent}<AgentMark agent={edit.agent} />{/if}
    <b>{callName(edit)}</b>
    <time datetime={new Date(startedAt).toISOString()}
      >{#if !isToday(startedAt, clock.minute)}{formatWhen(startedAt, clock.minute)}
      {/if}{formatClockTime(startedAt)}</time
    >
    <span class="end"><LineCounts added={edit.added} removed={edit.removed} /></span>
    <!-- eslint-disable-next-line svelte/no-navigation-without-resolve -- callAddress resolves it -->
    <a href={callAddress(edit.toolCall.chat_id, edit.toolCall.id)}>Show in chat</a>
  </header>
  {#if problem}
    <p role="alert">{problem} <Button onclick={() => void load()}>Retry</Button></p>
  {:else if lines?.length === 0}
    <p>No lines to show</p>
  {:else if lines}
    <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
    <!-- The arrow keys scroll it sideways once it has focus. -->
    <div class="lines" tabindex="0" role="region" aria-label="Lines">
      <table>
        <tbody>
          {#each lines.slice(0, shownCount) as line, index (index)}
            <tr class={line.type}><td class="number">{line.number ?? "⋯"}</td><td class="sign">{signs[line.type]}</td><td class="text">{showUnseen(line.text)}</td></tr>
          {/each}
        </tbody>
      </table>
    </div>
    {#if hiddenCount > 0}
      <p><Button onclick={() => (shownCount += linesPerPage)}>Show {Math.min(hiddenCount, linesPerPage)} more lines</Button></p>
    {/if}
  {/if}
</section>

<style>
  section {
    border: 1px solid var(--border);
    border-radius: var(--radius-medium);
    background: var(--background);
    overflow: hidden;
  }

  header {
    min-height: 34px;
    padding: 0 10px;
    background: var(--background-subtle);
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: calc(13px * var(--text-scale));

    @media (width < 720px) {
      min-height: 44px;
    }
  }

  b {
    min-width: 0;
    font-weight: 500;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  time {
    flex: none;
    font-size: calc(12px * var(--text-scale));
    font-variant-numeric: tabular-nums;
    color: var(--text-tertiary);
  }

  .end {
    flex: none;
    margin-left: auto;
    display: flex;
    gap: 4px;
  }

  a {
    flex: none;
    font-size: calc(12px * var(--text-scale));
    color: var(--text-secondary);
    text-underline-offset: 2px;

    &:hover {
      color: var(--text);
    }

    @media (width < 720px) {
      padding: 14px 0;
    }
  }

  .lines {
    border-top: 1px solid var(--border);
    padding: 4px 0;
    overflow: auto hidden;

    &:focus-visible {
      outline-offset: -2px;
    }
  }

  table {
    min-width: 100%;
    border-spacing: 0;
    font: 400 calc(12px * var(--text-scale)) / calc(20px * var(--text-scale)) var(--mono);
    letter-spacing: 0;
  }

  td {
    padding: 0;
    white-space: pre;
  }

  .number,
  .sign {
    vertical-align: top;
  }

  .number {
    width: 48px;
    min-width: 48px;
    padding-right: 10px;
    text-align: right;
    color: var(--text-tertiary);
    user-select: none;
  }

  .sign {
    width: 16px;
    min-width: 16px;
  }

  .text {
    white-space: var(--code-space);
    overflow-wrap: var(--code-break);
    padding-right: 10px;
    tab-size: 4;
  }

  .added {
    background: var(--added-background);
    color: var(--added);
  }

  .removed {
    background: var(--removed-background);
    color: var(--removed);
  }

  p {
    padding: 8px 10px;
    border-top: 1px solid var(--border);
    font-size: calc(13px * var(--text-scale));
    color: var(--text-secondary);
  }
</style>
