<script lang="ts">
  import { agentNames } from "$lib/chats/labels";
  import AgentMark from "$lib/components/AgentMark.svelte";
  import type { ChatUsage } from "$lib/messages/replies";
  import Meter from "./Meter.svelte";

  let { title, usage }: { title: string; usage: ChatUsage } = $props();

  const number = new Intl.NumberFormat("en-IE");

  const total = $derived(
    usage.tokens.reduce((sum, tokens) => ({ input: sum.input + tokens.input, cached: sum.cached + tokens.cached, output: sum.output + tokens.output }), { input: 0, cached: 0, output: 0 })
  );
</script>

<section aria-label="This chat">
  <h3>{title}</h3>
  {#if usage.context_used !== null && usage.context_size}
    <Meter label="Context" percent={Math.round((usage.context_used / usage.context_size) * 100)} detail="{number.format(usage.context_used)} of {number.format(usage.context_size)}" />
  {/if}
  {#if usage.tokens.length > 0}
    <table>
      <thead>
        <tr><th>Tokens</th><th>Input</th><th>Cached</th><th>Output</th></tr>
      </thead>
      <tbody>
        {#each usage.tokens as tokens (tokens.agent)}
          <tr>
            <td><span class="agent"><AgentMark agent={tokens.agent} /></span>{agentNames[tokens.agent]}</td>
            <td>{number.format(tokens.input)}</td><td>{number.format(tokens.cached)}</td><td>{number.format(tokens.output)}</td>
          </tr>
        {/each}
        {#if usage.tokens.length > 1}
          <tr class="total"><td>Total</td><td>{number.format(total.input)}</td><td>{number.format(total.cached)}</td><td>{number.format(total.output)}</td></tr>
        {/if}
      </tbody>
    </table>
  {:else}
    <p>No figures yet</p>
  {/if}
</section>

<style>
  h3 {
    min-height: 32px;
    padding: 6px 0;
    font-size: 13px;
    font-weight: 600;
    line-height: 20px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;

    @media (width < 720px) {
      font-size: 14px;
    }
  }

  table {
    width: 100%;
    margin-top: 8px;
    border: 1px solid var(--border);
    border-radius: var(--radius-large);
    border-spacing: 0;
    background: var(--background);
    font-size: 12px;
    text-align: right;
    font-variant-numeric: tabular-nums;
  }

  th,
  td {
    height: 32px;
    padding: 0 0 0 6px;
    border-bottom: 1px solid var(--border);
    white-space: nowrap;

    &:first-child {
      padding-left: 10px;
      text-align: left;
    }

    &:last-child {
      padding-right: 10px;
    }
  }

  th {
    font-weight: 500;
    color: var(--text-tertiary);
  }

  tr:last-child td {
    border-bottom: 0;
  }

  tbody td:first-child,
  .total {
    font-weight: 500;
  }

  .agent {
    display: none;
  }

  p {
    font-size: 13px;
    color: var(--text-tertiary);
  }

  @container panel (width >= 520px) {
    table {
      margin-top: 12px;
      font-size: 13px;
    }

    th {
      font-size: 12px;
    }

    td {
      height: 36px;
    }

    th,
    td {
      &:first-child {
        padding-left: 14px;
      }

      &:last-child {
        padding-right: 14px;
      }
    }

    .agent {
      width: 20px;
      display: inline-block;
      color: var(--text-secondary);
    }
  }
</style>
