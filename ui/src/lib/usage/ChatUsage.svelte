<script lang="ts">
  import { agentNames } from "$lib/chats/labels";
  import AgentMark from "$lib/components/AgentMark.svelte";
  import type { ChatUsage } from "$lib/messages/replies";
  import type { Agent } from "$lib/messages/rows";
  import Meter from "./Meter.svelte";
  import { nearPercent } from "./plans";

  /** `childAgents` run the subagents whose tokens count for chats of their own. */
  let { agent, title, usage, childAgents }: { agent: Agent | null; title: string; usage: ChatUsage; childAgents: Agent[] } = $props();

  const exact = new Intl.NumberFormat("en-IE");
  const short = new Intl.NumberFormat("en-IE", { notation: "compact", maximumSignificantDigits: 3 });

  const names = new Intl.ListFormat("en-IE");

  const kinds = [
    { key: "input", label: "New" },
    { key: "cached", label: "Cached" },
    { key: "output", label: "Output" },
  ] as const;
</script>

<section aria-label="This chat" style:--agent-colour={agent ? `var(--agent-${agent})` : null}>
  <h3>{title}</h3>
  {#if usage.context_used !== null && usage.context_size}
    {@const percent = Math.round((usage.context_used / usage.context_size) * 100)}
    <Meter label="Context" {percent} isNear={percent >= nearPercent} detail="{short.format(usage.context_used)} of {short.format(usage.context_size)}" />
  {/if}
  {#each usage.tokens as tokens (tokens.agent)}
    <dl aria-label="Tokens of {agentNames[tokens.agent]}">
      {#if usage.tokens.length > 1}<AgentMark agent={tokens.agent} />{/if}
      {#each kinds as { key, label } (key)}
        <div>
          <dt>{label}</dt>
          <dd title={exact.format(tokens[key])}>{short.format(tokens[key])}</dd>
        </div>
      {/each}
    </dl>
  {:else}
    <p>No figures yet</p>
  {/each}
  {#if childAgents.length > 0}<p>Subagents in {names.format(childAgents.map(agent => agentNames[agent]))}</p>{/if}
</section>

<style>
  section {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 14px;
  }

  h3 {
    font-size: calc(13px * var(--text-scale));
    font-weight: 600;
    line-height: calc(24px * var(--text-scale));
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;

    @media (width < 720px) {
      font-size: calc(14px * var(--text-scale));
    }
  }

  dl {
    margin: 0;
    display: flex;
    align-items: center;
    gap: 12px;

    & > div {
      flex: 1;
      min-width: 0;
    }
  }

  dt {
    font-size: calc(12px * var(--text-scale));
    line-height: calc(18px * var(--text-scale));
    color: var(--text-tertiary);
  }

  dd {
    margin: 0;
    font-size: calc(15px * var(--text-scale));
    font-weight: 600;
    line-height: calc(22px * var(--text-scale));
    font-variant-numeric: tabular-nums;
  }

  p {
    font-size: calc(13px * var(--text-scale));
    color: var(--text-tertiary);
  }
</style>
