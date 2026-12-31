<script lang="ts">
  import { agentNames } from "$lib/chats/labels";
  import Notice from "$lib/components/Notice.svelte";
  import type { AgentChoice } from "$lib/messages/replies";
  import AgentRow from "./AgentRow.svelte";

  /** Says what to install when no agent can be used, and what to update when one is too old. */
  let { agents }: { agents: AgentChoice[] } = $props();

  let problem = $state<string | null>(null);

  const hasNone = $derived(agents.every(choice => !choice.is_available));
  const tooOld = $derived(agents.filter(choice => choice.problem?.kind === "too_old"));
  const shown = $derived(hasNone ? agents : tooOld);
  const title = $derived.by(() => {
    if (tooOld.length > 0) return `Update ${tooOld.map(choice => agentNames[choice.agent]).join(" and ")}`;
    return agents.every(choice => choice.problem?.kind === "not_installed") ? "Install an agent" : "No agent can start";
  });
</script>

{#if shown.length > 0}
  <Notice {title}>
    <ul>
      {#each shown as choice (choice.agent)}<AgentRow {choice} report={found => (problem = found)} />{/each}
    </ul>
    {#if problem}<p role="alert">{problem}</p>{/if}
  </Notice>
{/if}
