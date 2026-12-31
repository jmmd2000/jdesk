<script lang="ts">
  import type { Agent } from "$lib/messages/rows";
  import AgentMark from "./AgentMark.svelte";

  /** The marks of the agents that a chat used, the current one first. Up to three share the place of one, with the current one at the lower right. */
  let { agents }: { agents: Agent[] } = $props();

  const shown = $derived(agents.slice(0, 3));
</script>

<span class={["stack", { two: shown.length === 2, three: shown.length === 3 }]}>
  {#each shown as agent (agent)}<AgentMark {agent} />{/each}
</span>

<style>
  .stack {
    flex: none;
    align-self: center;
    position: relative;
    width: 14px;
    height: 14px;
    display: block;
  }

  /* Two or three marks reach 2 pixels over each edge, which makes them look as large as one. */
  .two > :global(*),
  .three > :global(*) {
    position: absolute;
    right: -2px;
    bottom: -2px;
    width: 10px;
    height: 10px;
  }

  .two > :global(:nth-child(2)) {
    inset: -2px auto auto -2px;
  }

  .three > :global(*) {
    width: 8.5px;
    height: 8.5px;
  }

  .three > :global(:nth-child(2)) {
    inset: auto auto -2px -2px;
  }

  .three > :global(:nth-child(3)) {
    inset: -2px auto auto 2.75px;
  }
</style>
